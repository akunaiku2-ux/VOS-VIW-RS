//! Panel geoms: each function draws data ink only (frames, axes and
//! titles are owned by the crate root). Coordinates are always data
//! units mapped through [`pt`]; categorical slots use 0-based indices.

use crate::stats;
use crate::{Cols, Ctx, Plot, StudioError};
use res_svg::SvgDoc;
use res_tabular::{Cell, Table};

pub(crate) type Res<T> = Result<T, StudioError>;

fn ok(result: Result<(), res_svg::SvgError>) -> Res<()> {
    result.map_err(|e| StudioError::Render(e.to_string()))
}

/// Axis transform by code: 0 identity, 1 log10, 2 sqrt.
pub fn tf(code: u8, v: f64) -> f64 {
    match code {
        1 if v > 0.0 => v.log10(),
        2 if v >= 0.0 => v.sqrt(),
        1 | 2 => f64::NEG_INFINITY,
        _ => v,
    }
}

/// Map data coordinates to pixels inside `plot` (inverted domains and
/// scale transforms supported; non-finite results clamp to the edge).
pub fn pt(plot: Plot, xdom: (f64, f64), ydom: (f64, f64), x: f64, y: f64) -> (f64, f64) {
    let x = tf(plot.tx, x);
    let y = tf(plot.ty, y);
    let mut fx = if xdom.1 != xdom.0 {
        (x - xdom.0) / (xdom.1 - xdom.0)
    } else {
        0.5
    };
    let mut fy = if ydom.1 != ydom.0 {
        (y - ydom.0) / (ydom.1 - ydom.0)
    } else {
        0.5
    };
    if !fx.is_finite() {
        fx = 0.0;
    }
    if !fy.is_finite() {
        fy = 0.0;
    }
    (
        plot.x0 + fx * (plot.x1 - plot.x0),
        plot.y1 - fy * (plot.y1 - plot.y0),
    )
}

/// Polyline path data (`M .. L ..`) with fixed 2-decimal coordinates.
pub fn polyline(pts: &[(f64, f64)]) -> String {
    let mut d = String::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        if d.is_empty() {
            d.push_str(&format!("M{x:.2} {y:.2}"));
        } else {
            let _ = i;
            d.push_str(&format!("L{x:.2} {y:.2}"));
        }
    }
    d
}

/// Days-from-civil (Howard Hinnant's algorithm) for `YYYY-MM-DD`.
fn iso_to_days(text: &str) -> Option<f64> {
    let date = text.get(..10)?;
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let yy = if m <= 2 { y - 1 } else { y };
    let era = if yy >= 0 { yy } else { yy - 399 } / 400;
    let yoe = yy - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) as f64)
}

/// Numeric coercion of a cell (dates become day numbers).
pub fn cell_number(cell: &Cell) -> Option<f64> {
    match cell {
        Cell::Integer(v) => Some(*v as f64),
        Cell::Numeric(v) if v.is_finite() => Some(*v),
        Cell::Date(s) => iso_to_days(s),
        Cell::Text(s) => s.trim().parse::<f64>().ok().filter(|v| v.is_finite()),
        _ => None,
    }
}

/// True when the column's observed values are mostly numeric.
pub fn col_is_numeric(table: &Table, col: usize) -> bool {
    let mut numeric = 0usize;
    let mut other = 0usize;
    for row in &table.rows {
        match row.get(col) {
            Some(Cell::Missing) | None => {}
            Some(cell) => {
                if cell_number(cell).is_some() {
                    numeric += 1;
                } else {
                    other += 1;
                }
            }
        }
    }
    numeric > 0 && numeric >= other
}

/// Display text of a cell (missing -> empty string).
pub fn cell_text(table: &Table, row: usize, col: usize) -> String {
    table
        .rows
        .get(row)
        .and_then(|r| r.get(col))
        .map(|c| c.display())
        .unwrap_or_default()
}

/// Distinct values in first-appearance order.
pub fn distinct_in_order(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        if !out.contains(v) {
            out.push(v.clone());
        }
    }
    out
}

/// Split rows into groups by an optional categorical column.
pub fn group_rows(table: &Table, rows: &[usize], col: Option<usize>) -> Vec<(String, Vec<usize>)> {
    match col {
        None => vec![(String::new(), rows.to_vec())],
        Some(c) => {
            let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
            for &r in rows {
                let key = cell_text(table, r, c);
                match groups.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, members)) => members.push(r),
                    None => groups.push((key, vec![r])),
                }
            }
            groups
        }
    }
}

/// Numeric values of a column over the row subset.
pub fn num_values(table: &Table, rows: &[usize], col: usize) -> Vec<f64> {
    rows.iter()
        .filter_map(|&r| table.rows.get(r).and_then(|row| row.get(col)))
        .filter_map(cell_number)
        .collect()
}

/// Paired numeric values (rows complete in both columns).
pub fn num_pairs(table: &Table, rows: &[usize], cx: usize, cy: usize) -> Vec<(f64, f64)> {
    rows.iter()
        .filter_map(|&r| {
            let row = table.rows.get(r)?;
            Some((cell_number(row.get(cx)?)?, cell_number(row.get(cy)?)?))
        })
        .collect()
}

/// Text values of a column over the row subset.
pub fn text_values(table: &Table, rows: &[usize], col: usize) -> Vec<String> {
    rows.iter().map(|&r| cell_text(table, r, col)).collect()
}

fn required(col: Option<usize>, name: &str) -> Res<usize> {
    col.ok_or_else(|| StudioError::InvalidInput(format!("mapping.{name} is required")))
}

fn point_radius(ctx: &Ctx, table: &Table, row: usize, size_col: Option<usize>) -> f64 {
    let base = (ctx.font * 0.09).max(1.2);
    match size_col.and_then(|c| table.rows.get(row).and_then(|r| r.get(c))) {
        Some(cell) => match cell_number(cell) {
            Some(v) if v > 0.0 => (base * v.sqrt()).clamp(0.8, ctx.font * 0.8),
            _ => base,
        },
        None => base,
    }
}

pub(crate) fn require_cols(table: &Table, cols: &Cols, kind_needs: &[&str]) -> Res<()> {
    let check = |col: Option<usize>, name: &str| -> Res<()> {
        if let Some(i) = col {
            if i >= table.columns.len() {
                return Err(StudioError::InvalidInput(format!(
                    "mapping.{name} column index out of range"
                )));
            }
        }
        Ok(())
    };
    check(cols.x, "x")?;
    check(cols.y, "y")?;
    check(cols.color, "color")?;
    check(cols.fill, "fill")?;
    check(cols.size, "size")?;
    check(cols.shape, "shape")?;
    check(cols.facet, "facet")?;
    check(cols.label, "label")?;
    for need in kind_needs {
        let present = match *need {
            "x" => cols.x.is_some(),
            "y" => cols.y.is_some(),
            "facet" => cols.facet.is_some(),
            _ => true,
        };
        if !present {
            return Err(StudioError::InvalidInput(format!(
                "chart kind requires mapping.{need}"
            )));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- geoms

pub(crate) fn geom_scatter(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    let groups = group_rows(ctx.table, rows, cols.color.or(cols.fill));
    for (gi, (_, members)) in groups.iter().enumerate() {
        let colour = ctx.palette.color(gi);
        for &r in members {
            if let Some((x, y)) = table_pair(ctx.table, r, cx, cy) {
                let (px, py) = pt(plot, xdom, ydom, x, y);
                ok(svg.circle(px, py, point_radius(ctx, ctx.table, r, cols.size), &colour))?;
            }
        }
    }
    Ok(())
}

fn table_pair(table: &Table, row: usize, cx: usize, cy: usize) -> Option<(f64, f64)> {
    let r = table.rows.get(row)?;
    Some((cell_number(r.get(cx)?)?, cell_number(r.get(cy)?)?))
}

pub(crate) fn geom_jitter(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let horizontal = !vertical_cats(ctx, cols)
        && cols.x.is_some_and(|cx| col_is_numeric(ctx.table, cx))
        && cols.y.is_some_and(|cy| !col_is_numeric(ctx.table, cy));
    let (cat_col, val_col) = if horizontal {
        (required(cols.y, "y")?, required(cols.x, "x")?)
    } else {
        (required(cols.x, "x")?, required(cols.y, "y")?)
    };
    let cats = ctx.categories.clone();
    let mut rng = res_model::SeededRng::new(ctx.recipe.options.seed);
    let groups = group_rows(ctx.table, rows, cols.color);
    for (gi, (_, members)) in groups.iter().enumerate() {
        let colour = ctx.palette.color(gi);
        for &r in members {
            let cat = cell_text(ctx.table, r, cat_col);
            let slot = cats.iter().position(|c| *c == cat).unwrap_or(0) as f64;
            let value = ctx
                .table
                .rows
                .get(r)
                .and_then(|row| row.get(val_col))
                .and_then(cell_number);
            if let Some(v) = value {
                let off = (rng.next_unit_f64() - 0.5) * 0.7;
                let (px, py) = if horizontal {
                    pt(plot, xdom, ydom, v, slot + off)
                } else {
                    pt(plot, xdom, ydom, slot + off, v)
                };
                ok(svg.circle(px, py, (ctx.font * 0.07).max(1.0), &colour))?;
            }
        }
    }
    Ok(())
}

pub(crate) fn geom_line(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    let groups = group_rows(ctx.table, rows, cols.color.or(cols.fill));
    for (gi, (_, members)) in groups.iter().enumerate() {
        let mut pts: Vec<(f64, f64)> = num_pairs(ctx.table, members, cx, cy);
        pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let pixels: Vec<(f64, f64)> = pts
            .iter()
            .map(|&(x, y)| pt(plot, xdom, ydom, x, y))
            .collect();
        let d = polyline(&pixels);
        if !d.is_empty() {
            let colour = ctx.palette.color(gi);
            ok(svg.path(&d, "none", &colour, 1.0))?;
        }
    }
    Ok(())
}

pub(crate) fn geom_smooth(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    let pairs = num_pairs(ctx.table, rows, cx, cy);
    if pairs.len() < 3 {
        return Ok(());
    }
    // Include the raw points faintly under the fit.
    let colour = ctx.palette.color(0);
    let r = (ctx.font * 0.06).max(1.0);
    for &(x, y) in &pairs {
        let (px, py) = pt(plot, xdom, ydom, x, y);
        ok(svg.circle(px, py, r, &ctx.theme.point))?;
    }
    let xs: Vec<f64> = pairs.iter().map(|p| p.0).collect();
    let ys: Vec<f64> = pairs.iter().map(|p| p.1).collect();
    let grid: Vec<f64> = (0..=48)
        .map(|i| xdom.0 + (xdom.1 - xdom.0) * i as f64 / 48.0)
        .collect();
    let (fit, band): (Vec<f64>, Option<Vec<f64>>) =
        if ctx.recipe.options.smooth_method.eq_ignore_ascii_case("lm") {
            match stats::ols(&xs, &ys) {
                Some(fit) => {
                    let band = ctx
                        .recipe
                        .options
                        .show_ci_ribbon
                        .then(|| grid.iter().map(|&x| fit.ci_half_width(x)).collect());
                    (grid.iter().map(|&x| fit.predict(x)).collect(), band)
                }
                None => (Vec::new(), None),
            }
        } else {
            let fit = stats::loess(&xs, &ys, 0.75, &grid);
            let band = if ctx.recipe.options.show_ci_ribbon {
                // Constant-width band from loess residual spread.
                let fitted_at_data = stats::loess(&xs, &ys, 0.75, &xs);
                let resid: Vec<f64> = ys.iter().zip(&fitted_at_data).map(|(y, f)| y - f).collect();
                let s = stats::sd(&resid);
                let k = (0.75 * xs.len() as f64).max(2.0);
                let half =
                    stats::t_crit_975((xs.len().saturating_sub(2).max(1)) as f64) * s / k.sqrt();
                Some(vec![half; grid.len()])
            } else {
                None
            };
            (fit, band)
        };
    if let Some(half) = &band {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for (i, &gx) in grid.iter().enumerate() {
            pts.push(pt(plot, xdom, ydom, gx, fit[i] + half[i]));
        }
        for (i, &gx) in grid.iter().enumerate().rev() {
            pts.push(pt(plot, xdom, ydom, gx, fit[i] - half[i]));
        }
        let d = format!("{}Z", polyline(&pts));
        if !d.is_empty() {
            ok(svg.path(&d, &colour, "none", 0.18))?;
        }
    }
    let pixels: Vec<(f64, f64)> = grid
        .iter()
        .zip(&fit)
        .map(|(&gx, &fy)| pt(plot, xdom, ydom, gx, fy))
        .collect();
    let d = polyline(&pixels);
    if !d.is_empty() {
        ok(svg.path(&d, "none", &colour, 1.0))?;
    }
    Ok(())
}

pub(crate) fn geom_histogram(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let values = num_values(ctx.table, rows, cx);
    if values.is_empty() {
        return Ok(());
    }
    let bins = ctx.recipe.options.bins.max(1);
    let lo = xdom.0;
    let width = (xdom.1 - xdom.0) / bins as f64;
    if !(width > 0.0) {
        return Ok(());
    }
    let mut counts = vec![0usize; bins];
    for &v in &values {
        let tv = tf(plot.tx, v);
        if tv.is_finite() {
            let idx = (((tv - lo) / width) as usize).min(bins - 1);
            counts[idx] += 1;
        }
    }
    let colour = ctx.palette.color(0);
    for (i, &count) in counts.iter().enumerate() {
        if count == 0 {
            continue;
        }
        let x_left = lo + i as f64 * width;
        let (px0, py_top) = pt(plot, xdom, ydom, x_left, count as f64);
        let (px1, py_bot) = pt(plot, xdom, ydom, x_left + width, 0.0);
        ok(svg.rect(px0, py_top, (px1 - px0).max(0.0), py_bot - py_top, &colour))?;
    }
    Ok(())
}

fn density_grid(values: &[f64], xdom: (f64, f64)) -> Vec<(f64, f64)> {
    let bw = stats::kde_bandwidth(values);
    let grid: Vec<f64> = (0..=64)
        .map(|i| xdom.0 + (xdom.1 - xdom.0) * i as f64 / 64.0)
        .collect();
    let dens = stats::kde_eval(values, &grid, bw);
    grid.into_iter().zip(dens).collect()
}

pub(crate) fn geom_density(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let groups = group_rows(ctx.table, rows, cols.color.or(cols.fill));
    for (gi, (_, members)) in groups.iter().enumerate() {
        let values = num_values(ctx.table, members, cx);
        if values.len() < 2 {
            continue;
        }
        let curve = density_grid(&values, xdom);
        let pixels: Vec<(f64, f64)> = curve
            .iter()
            .map(|&(x, y)| pt(plot, xdom, ydom, x, y))
            .collect();
        let colour = ctx.palette.color(gi);
        // Filled area under the curve, then the stroke on top.
        let mut area = pixels.clone();
        if let (Some(first), Some(last)) = (area.first().copied(), area.last().copied()) {
            let base_y = pt(plot, xdom, ydom, xdom.0, 0.0).1;
            area.push((last.0, base_y));
            area.insert(0, (first.0, base_y));
            let d = format!("{}Z", polyline(&area));
            ok(svg.path(&d, &colour, "none", 0.25))?;
        }
        let d = polyline(&pixels);
        if !d.is_empty() {
            ok(svg.path(&d, "none", &colour, 1.0))?;
        }
    }
    Ok(())
}

/// Is the x column categorical (non-numeric) while y is numeric?
fn vertical_cats(ctx: &Ctx, cols: &Cols) -> bool {
    match (cols.x, cols.y) {
        (Some(cx), Some(cy)) => !col_is_numeric(ctx.table, cx) && col_is_numeric(ctx.table, cy),
        _ => false,
    }
}

fn box_path(
    svg: &mut SvgDoc,
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
    horizontal: bool,
    slot: f64,
    stats: &stats::BoxStats,
    colour: &str,
    half_width: f64,
) -> Res<()> {
    let v = |value: f64, offset: f64| -> (f64, f64) {
        if horizontal {
            pt(plot, xdom, ydom, value, slot + offset)
        } else {
            pt(plot, xdom, ydom, slot + offset, value)
        }
    };
    // Box rect (q1..q3) via two corners.
    let (ax, ay) = v(stats.q1, -half_width);
    let (bx, by) = v(stats.q3, half_width);
    ok(svg.rect_stroked(
        ax.min(bx),
        ay.min(by),
        (bx - ax).abs(),
        (by - ay).abs(),
        colour,
        &crate::theme::INK,
    ))?;
    // Median line.
    let (mx0, my0) = v(stats.median, -half_width);
    let (mx1, my1) = v(stats.median, half_width);
    ok(svg.line(mx0, my0, mx1, my1, &crate::theme::INK))?;
    // Whiskers.
    let (wx0, wy0) = v(stats.whisker_lo, 0.0);
    let (wx1, wy1) = v(stats.whisker_hi, 0.0);
    ok(svg.line(wx0, wy0, wx1, wy1, &crate::theme::INK))?;
    // Whisker caps.
    let (c00, c01) = v(stats.whisker_lo, -half_width * 0.5);
    let (c10, c11) = v(stats.whisker_lo, half_width * 0.5);
    ok(svg.line(c00, c01, c10, c11, &crate::theme::INK))?;
    let (d00, d01) = v(stats.whisker_hi, -half_width * 0.5);
    let (d10, d11) = v(stats.whisker_hi, half_width * 0.5);
    ok(svg.line(d00, d01, d10, d11, &crate::theme::INK))?;
    Ok(())
}

pub(crate) fn geom_boxplot(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let horizontal = !vertical_cats(ctx, cols)
        && cols.x.is_some_and(|cx| col_is_numeric(ctx.table, cx))
        && cols.y.is_some_and(|cy| !col_is_numeric(ctx.table, cy));
    let (cat_col, val_col) = if horizontal {
        (required(cols.y, "y")?, required(cols.x, "x")?)
    } else {
        (required(cols.x, "x")?, required(cols.y, "y")?)
    };
    let cats = ctx.categories.clone();
    for (slot, cat) in cats.iter().enumerate() {
        let members: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| cell_text(ctx.table, r, cat_col) == *cat)
            .collect();
        let values = num_values(ctx.table, &members, val_col);
        if let Some(bs) = stats::box_stats(&values) {
            let colour = ctx.palette.color(slot);
            box_path(
                svg,
                plot,
                xdom,
                ydom,
                horizontal,
                slot as f64,
                &bs,
                &colour,
                0.3,
            )?;
        }
    }
    // Single-series fallback: no categorical column at all.
    if cats.is_empty() {
        let values = num_values(ctx.table, rows, val_col);
        if let Some(bs) = stats::box_stats(&values) {
            box_path(
                svg,
                plot,
                xdom,
                ydom,
                horizontal,
                0.0,
                &bs,
                &ctx.palette.color(0),
                0.3,
            )?;
        }
    }
    Ok(())
}

pub(crate) fn geom_violin(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let horizontal = !vertical_cats(ctx, cols)
        && cols.x.is_some_and(|cx| col_is_numeric(ctx.table, cx))
        && cols.y.is_some_and(|cy| !col_is_numeric(ctx.table, cy));
    let (cat_col, val_col) = if horizontal {
        (required(cols.y, "y")?, required(cols.x, "x")?)
    } else {
        (required(cols.x, "x")?, required(cols.y, "y")?)
    };
    for (slot, cat) in ctx.categories.iter().enumerate() {
        let members: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| cell_text(ctx.table, r, cat_col) == *cat)
            .collect();
        let values = num_values(ctx.table, &members, val_col);
        if values.len() < 2 {
            continue;
        }
        let (vmin, vmax) = if horizontal { xdom } else { ydom };
        let curve = density_grid(&values, (vmin, vmax));
        let max_d = curve.iter().map(|p| p.1).fold(0.0f64, f64::max).max(1e-9);
        let colour = ctx.palette.color(slot);
        let mut outline: Vec<(f64, f64)> = Vec::new();
        for &(val, dens) in &curve {
            let off = 0.4 * dens / max_d;
            let p = if horizontal {
                pt(plot, xdom, ydom, val, slot as f64 + off)
            } else {
                pt(plot, xdom, ydom, slot as f64 + off, val)
            };
            outline.push(p);
        }
        for &(val, dens) in curve.iter().rev() {
            let off = -0.4 * dens / max_d;
            let p = if horizontal {
                pt(plot, xdom, ydom, val, slot as f64 + off)
            } else {
                pt(plot, xdom, ydom, slot as f64 + off, val)
            };
            outline.push(p);
        }
        let d = format!("{}Z", polyline(&outline));
        ok(svg.path(&d, &colour, &crate::theme::INK, 0.55))?;
        let med = stats::quantile_sorted(&stats::sorted(&values), 0.5);
        let (mx0, my0) = if horizontal {
            pt(plot, xdom, ydom, med, slot as f64 - 0.4)
        } else {
            pt(plot, xdom, ydom, slot as f64 - 0.4, med)
        };
        let (mx1, my1) = if horizontal {
            pt(plot, xdom, ydom, med, slot as f64 + 0.4)
        } else {
            pt(plot, xdom, ydom, slot as f64 + 0.4, med)
        };
        ok(svg.line(mx0, my0, mx1, my1, &crate::theme::INK))?;
    }
    Ok(())
}

pub(crate) fn geom_bar(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cats = ctx.categories.clone();
    let use_mean = cols.y.is_some_and(|cy| col_is_numeric(ctx.table, cy));
    for (slot, cat) in cats.iter().enumerate() {
        let members: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| cell_text(ctx.table, r, cx) == *cat)
            .collect();
        let value = if use_mean {
            let vals = num_values(ctx.table, &members, cols.y.expect("checked"));
            if vals.is_empty() {
                continue;
            }
            stats::mean(&vals)
        } else {
            members.len() as f64
        };
        let (px0, py_top) = pt(plot, xdom, ydom, slot as f64 - 0.35, value);
        let (px1, py_bot) = pt(plot, xdom, ydom, slot as f64 + 0.35, 0.0);
        let colour = ctx.palette.color(slot);
        ok(svg.rect(px0, py_top, (px1 - px0).max(0.0), py_bot - py_top, &colour))?;
        if ctx.recipe.options.show_values {
            let _ = svg.text_centered(
                (px0 + px1) / 2.0,
                py_top - ctx.font * 0.15,
                ctx.font * 0.8,
                &format_num(value),
            );
        }
    }
    Ok(())
}

/// Compact number formatting (no exponent, trimmed zeros).
pub fn format_num(v: f64) -> String {
    if v == 0.0 {
        return "0".to_string();
    }
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

pub(crate) fn geom_tile(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    let fill_col = cols.fill.or(cols.color);
    // Aggregate mean fill per cell.
    let mut cells: std::collections::BTreeMap<(String, String), Vec<f64>> =
        std::collections::BTreeMap::new();
    for &r in rows {
        let key = (cell_text(ctx.table, r, cx), cell_text(ctx.table, r, cy));
        let mut pushed = false;
        if let Some(fc) = fill_col {
            if let Some(row) = ctx.table.rows.get(r) {
                if let Some(cell) = row.get(fc) {
                    if let Some(v) = cell_number(cell) {
                        cells.entry(key.clone()).or_default().push(v);
                        pushed = true;
                    }
                }
            }
        }
        if !pushed {
            cells.entry(key).or_default().push(1.0);
        }
    }
    let all: Vec<f64> = cells
        .values()
        .filter_map(|vs| {
            if vs.is_empty() {
                None
            } else {
                Some(stats::mean(vs))
            }
        })
        .collect();
    let lo = all.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    for (xi, xcat) in ctx.x_categories.iter().enumerate() {
        for (yi, ycat) in ctx.y_categories.iter().enumerate() {
            let (px0, py1) = pt(plot, xdom, ydom, xi as f64 - 0.5, yi as f64 - 0.5);
            let (px1, py0) = pt(plot, xdom, ydom, xi as f64 + 0.5, yi as f64 + 0.5);
            let colour = match cells.get(&(xcat.clone(), ycat.clone())) {
                Some(vs) if !vs.is_empty() => {
                    let m = stats::mean(vs);
                    let t = if hi > lo { (m - lo) / (hi - lo) } else { 0.5 };
                    ctx.palette.gradient(t)
                }
                _ => ctx.theme.panel.to_string(),
            };
            ok(svg.rect(
                px0.min(px1),
                py0.min(py1),
                (px1 - px0).abs(),
                (py1 - py0).abs(),
                &colour,
            ))?;
            if ctx.recipe.options.show_values {
                if let Some(vs) = cells.get(&(xcat.clone(), ycat.clone())) {
                    if !vs.is_empty() {
                        let _ = svg.text_centered(
                            (px0 + px1) / 2.0,
                            (py0 + py1) / 2.0 + ctx.font * 0.3,
                            ctx.font * 0.75,
                            &format_num(stats::mean(vs)),
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

pub(crate) fn geom_raincloud(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let horizontal = !vertical_cats(ctx, cols)
        && cols.x.is_some_and(|cx| col_is_numeric(ctx.table, cx))
        && cols.y.is_some_and(|cy| !col_is_numeric(ctx.table, cy));
    let (cat_col, val_col) = if horizontal {
        (required(cols.y, "y")?, required(cols.x, "x")?)
    } else {
        (required(cols.x, "x")?, required(cols.y, "y")?)
    };
    let mut rng = res_model::SeededRng::new(ctx.recipe.options.seed);
    for (slot, cat) in ctx.categories.iter().enumerate() {
        let members: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| cell_text(ctx.table, r, cat_col) == *cat)
            .collect();
        let values = num_values(ctx.table, &members, val_col);
        if values.len() < 2 {
            continue;
        }
        let slot = slot as f64;
        let colour = ctx.palette.color(slot as usize);
        let (vmin, vmax) = if horizontal { xdom } else { ydom };
        // Half-KDE (left/top half).
        let curve = density_grid(&values, (vmin, vmax));
        let max_d = curve.iter().map(|p| p.1).fold(0.0f64, f64::max).max(1e-9);
        let mut outline: Vec<(f64, f64)> = Vec::new();
        for &(val, dens) in &curve {
            let off = -(0.42 * dens / max_d);
            outline.push(if horizontal {
                pt(plot, xdom, ydom, val, slot + off)
            } else {
                pt(plot, xdom, ydom, slot + off, val)
            });
        }
        for &(val, _dens) in curve.iter().rev() {
            outline.push(if horizontal {
                pt(plot, xdom, ydom, val, slot)
            } else {
                pt(plot, xdom, ydom, slot, val)
            });
        }
        let d = format!("{}Z", polyline(&outline));
        ok(svg.path(&d, &colour, "none", 0.45))?;
        // Slim boxplot beside the density.
        if let Some(bs) = stats::box_stats(&values) {
            let centre = slot + 0.22;
            let hw = 0.07;
            let v = |value: f64, off: f64| -> (f64, f64) {
                if horizontal {
                    pt(plot, xdom, ydom, value, centre + off)
                } else {
                    pt(plot, xdom, ydom, centre + off, value)
                }
            };
            let (ax, ay) = v(bs.q1, -hw);
            let (bx, by) = v(bs.q3, hw);
            ok(svg.rect_stroked(
                ax.min(bx),
                ay.min(by),
                (bx - ax).abs(),
                (by - ay).abs(),
                "none",
                &crate::theme::INK,
            ))?;
            let (mx0, my0) = v(bs.median, -hw);
            let (mx1, my1) = v(bs.median, hw);
            ok(svg.line(mx0, my0, mx1, my1, &crate::theme::INK))?;
            let (wx0, wy0) = v(bs.whisker_lo, 0.0);
            let (wx1, wy1) = v(bs.whisker_hi, 0.0);
            ok(svg.line(wx0, wy0, wx1, wy1, &crate::theme::INK))?;
        }
        // Jittered observations on the other side (seeded, capped).
        let mut sorted_members: Vec<f64> = values.clone();
        sorted_members.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let cap = 300usize;
        let stride = (sorted_members.len() / cap).max(1);
        let r = (ctx.font * 0.055).max(0.9);
        let mut idx = 0;
        while idx < sorted_members.len() {
            let val = sorted_members[idx];
            let off = rng.next_unit_f64() * 0.75 + 0.05;
            let (px, py) = if horizontal {
                pt(plot, xdom, ydom, val, slot + off)
            } else {
                pt(plot, xdom, ydom, slot + off, val)
            };
            ok(svg.circle(px, py, r, &colour))?;
            idx += stride;
        }
    }
    Ok(())
}

pub(crate) fn geom_ridgeline(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    let cats = ctx.categories.clone();
    let n = cats.len();
    if n == 0 {
        return Ok(());
    }
    let step = 1.0 / n as f64;
    for (gi, cat) in cats.iter().enumerate() {
        let members: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| cell_text(ctx.table, r, cy) == *cat)
            .collect();
        let values = num_values(ctx.table, &members, cx);
        if values.len() < 2 {
            continue;
        }
        let base = gi as f64 * step;
        let curve = density_grid(&values, xdom);
        let max_d = curve.iter().map(|p| p.1).fold(0.0f64, f64::max).max(1e-9);
        let colour = ctx.palette.color(gi);
        let mut outline: Vec<(f64, f64)> = Vec::new();
        for &(x, dens) in &curve {
            outline.push(pt(plot, xdom, ydom, x, base + 1.6 * step * dens / max_d));
        }
        for &(x, _) in curve.iter().rev() {
            outline.push(pt(plot, xdom, ydom, x, base));
        }
        let d = format!("{}Z", polyline(&outline));
        ok(svg.path(&d, &colour, &crate::theme::INK, 0.65))?;
        let (_, label_y) = pt(plot, xdom, ydom, xdom.0, base + step / 2.0);
        let _ = svg.text_centered(
            plot.x0 - ctx.font * 0.6,
            label_y + ctx.font * 0.3,
            ctx.font * 0.75,
            cat,
        );
    }
    Ok(())
}

pub(crate) fn geom_likert(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cy = required(cols.y, "y")?;
    let levels = ctx.recipe.options.likert_levels.max(3) as i64;
    let mid = levels as f64 / 2.0 + 0.5; // neutral level for odd counts
    let groups: Vec<String> = if cols.x.is_some() {
        ctx.categories.clone()
    } else {
        vec![String::new()]
    };
    for (gi, group) in groups.iter().enumerate() {
        let members: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| {
                cols.x.is_none() || cell_text(ctx.table, r, cols.x.expect("checked")) == *group
            })
            .collect();
        let values = num_values(ctx.table, &members, cy);
        if values.is_empty() {
            continue;
        }
        let mut counts = vec![0usize; levels as usize];
        for &v in &values {
            let lvl = (v.round() as i64).clamp(1, levels);
            counts[(lvl - 1) as usize] += 1;
        }
        let total = values.len() as f64;
        // Segments in signed percent coordinates: negatives grow
        // leftwards from 0, positives rightwards; the odd neutral
        // level is split in half across the centre.
        let mut segments: Vec<(i64, f64, f64)> = Vec::new();
        let mut left = 0.0f64;
        let mut right = 0.0f64;
        for level in 1..=levels {
            let pct = counts[(level - 1) as usize] as f64 * 100.0 / total;
            if pct <= 0.0 {
                continue;
            }
            let neutral = levels % 2 == 1 && (level as f64) == mid;
            if neutral {
                segments.push((level, -pct / 2.0, 0.0));
                segments.push((level, 0.0, pct / 2.0));
            } else if (level as f64) < mid {
                segments.push((level, left - pct, left));
                left -= pct;
            } else {
                segments.push((level, right, right + pct));
                right += pct;
            }
        }
        for (level, start, end) in segments {
            let colour = ctx.palette.likert_colour(level, levels);
            let (px0, py_top) = pt(plot, xdom, ydom, start, gi as f64 - 0.3);
            let (px1, py_bot) = pt(plot, xdom, ydom, end, gi as f64 + 0.3);
            ok(svg.rect(
                px0.min(px1),
                py_top.min(py_bot),
                (px1 - px0).abs(),
                (py_bot - py_top).abs(),
                &colour,
            ))?;
            if ctx.recipe.options.show_values && end - start >= 4.0 {
                let _ = svg.text_centered(
                    (px0 + px1) / 2.0,
                    (py_top + py_bot) / 2.0 + ctx.font * 0.3,
                    ctx.font * 0.7,
                    &format!("{:.0}%", end - start),
                );
            }
        }
    }
    Ok(())
}

pub(crate) fn geom_corr(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    spearman: bool,
) -> Res<()> {
    let _ = cols;
    let mut numeric_cols: Vec<usize> = (0..ctx.table.columns.len())
        .filter(|&c| col_is_numeric(ctx.table, c))
        .collect();
    if let Some(list) = &ctx.recipe.mapping.color {
        let names: Vec<usize> = list
            .split(',')
            .filter_map(|name| {
                let name = name.trim();
                ctx.table.columns.iter().position(|c| c.name == name)
            })
            .collect();
        if !names.is_empty() {
            numeric_cols = names;
        }
    }
    let k = numeric_cols.len();
    if k == 0 {
        return Ok(());
    }
    let cell_w = (plot.x1 - plot.x0) / k as f64;
    let cell_h = (plot.y1 - plot.y0) / k as f64;
    let gap = (cell_w.min(cell_h) * 0.06).max(1.0);
    for (j, &c) in numeric_cols.iter().enumerate() {
        let _ = svg.text_centered(
            plot.x0 + (j as f64 + 0.5) * cell_w,
            plot.y0 - ctx.font * 0.35,
            ctx.font * 0.7,
            &ctx.table.columns[c].name,
        );
    }
    for (i, &c) in numeric_cols.iter().enumerate() {
        let _ = svg.text_centered(
            plot.x0 - ctx.font * 0.5,
            plot.y0 + (i as f64 + 0.5) * cell_h + ctx.font * 0.3,
            ctx.font * 0.7,
            &ctx.table.columns[c].name,
        );
    }
    for i in 0..k {
        for j in 0..=i {
            let x = plot.x0 + j as f64 * cell_w + gap / 2.0;
            let y = plot.y0 + i as f64 * cell_h + gap / 2.0;
            let w = cell_w - gap;
            let h = cell_h - gap;
            if i == j {
                ok(svg.rect(x, y, w.max(0.0), h.max(0.0), &ctx.theme.panel))?;
                let _ = svg.text_centered(
                    x + w / 2.0,
                    y + h / 2.0 + ctx.font * 0.3,
                    ctx.font * 0.8,
                    "1.00",
                );
                continue;
            }
            let pair_list = num_pairs(ctx.table, rows, numeric_cols[j], numeric_cols[i]);
            let (xs, ys): (Vec<f64>, Vec<f64>) = pair_list.iter().cloned().unzip();
            let r_opt = if spearman {
                stats::spearman(&xs, &ys)
            } else {
                stats::pearson(&xs, &ys)
            };
            let (r, p) = match r_opt {
                Some(r) => (r, stats::p_from_r(r, xs.len())),
                None => (0.0, 1.0),
            };
            let colour = ctx.palette.diverging(r);
            ok(svg.rect(x, y, w.max(0.0), h.max(0.0), &colour))?;
            let label = format!("{r:.2}{}", stats::stars(p));
            let _ = svg.text_centered(
                x + w / 2.0,
                y + h / 2.0 + ctx.font * 0.3,
                ctx.font * 0.75,
                &label,
            );
        }
    }
    Ok(())
}

pub(crate) fn geom_lollipop(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    let mut bars: Vec<(usize, String, f64)> = Vec::new();
    for (slot, cat) in ctx.categories.iter().enumerate() {
        let members: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| cell_text(ctx.table, r, cx) == *cat)
            .collect();
        let vals = num_values(ctx.table, &members, cy);
        if vals.is_empty() {
            continue;
        }
        bars.push((slot, cat.clone(), stats::mean(&vals)));
    }
    bars.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let total = bars.len();
    for (rank, (slot, cat, value)) in bars.iter().enumerate() {
        let y = (total - 1 - rank) as f64;
        let _ = slot;
        let (px_base, py) = pt(plot, xdom, ydom, xdom.0, y);
        let (px_val, _) = pt(plot, xdom, ydom, *value, y);
        let colour = ctx.palette.color(rank);
        ok(svg.line(px_base, py, px_val, py, &colour))?;
        ok(svg.circle(px_val, py, (ctx.font * 0.11).max(1.5), &colour))?;
        let _ = svg.text_centered(
            plot.x0 - ctx.font * 0.6,
            py + ctx.font * 0.3,
            ctx.font * 0.75,
            cat,
        );
        if ctx.recipe.options.show_values {
            let _ = svg.text(
                px_val + ctx.font * 0.3,
                py + ctx.font * 0.3,
                &format_num(*value),
            );
        }
    }
    Ok(())
}

pub(crate) fn geom_dumbbell(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    let period_col = required(cols.facet, "facet")?;
    let periods = distinct_in_order(&text_values(ctx.table, rows, period_col));
    let entities = ctx.categories.clone();
    for (ei, entity) in entities.iter().enumerate() {
        let colour = ctx.palette.color(ei);
        let mut pts: Vec<(usize, f64)> = Vec::new();
        for (pi, period) in periods.iter().enumerate() {
            let members: Vec<usize> = rows
                .iter()
                .copied()
                .filter(|&r| {
                    cell_text(ctx.table, r, cx) == *entity
                        && cell_text(ctx.table, r, period_col) == *period
                })
                .collect();
            let vals = num_values(ctx.table, &members, cy);
            if !vals.is_empty() {
                pts.push((pi, stats::mean(&vals)));
            }
        }
        let pixels: Vec<(f64, f64)> = pts
            .iter()
            .map(|&(pi, v)| pt(plot, xdom, ydom, pi as f64, v))
            .collect();
        if pixels.len() >= 2 {
            let d = polyline(&pixels);
            ok(svg.path(&d, "none", &crate::theme::INK, 1.0))?;
        }
        for &(px, py) in &pixels {
            ok(svg.circle(px, py, (ctx.font * 0.09).max(1.2), &colour))?;
        }
        if let Some(&(lx, ly)) = pixels.last() {
            let _ = svg.text(lx + ctx.font * 0.4, ly + ctx.font * 0.3, entity);
        }
    }
    Ok(())
}

pub(crate) fn geom_bump(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    let period_col = required(cols.facet, "facet")?;
    let periods = distinct_in_order(&text_values(ctx.table, rows, period_col));
    let entities = ctx.categories.clone();
    // Mean value per entity per period.
    let mut values: Vec<Vec<Option<f64>>> = Vec::new();
    for entity in &entities {
        let mut row_vals = Vec::new();
        for period in &periods {
            let members: Vec<usize> = rows
                .iter()
                .copied()
                .filter(|&r| {
                    cell_text(ctx.table, r, cx) == *entity
                        && cell_text(ctx.table, r, period_col) == *period
                })
                .collect();
            let vals = num_values(ctx.table, &members, cy);
            row_vals.push(if vals.is_empty() {
                None
            } else {
                Some(stats::mean(&vals))
            });
        }
        values.push(row_vals);
    }
    // Ranks per period (1 = highest value).
    let mut ranks: Vec<Vec<Option<f64>>> = vec![vec![None; periods.len()]; entities.len()];
    for p in 0..periods.len() {
        let mut present: Vec<(usize, f64)> = values
            .iter()
            .enumerate()
            .filter_map(|(ei, row)| row[p].map(|v| (ei, v)))
            .collect();
        present.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        for (rank, (ei, _)) in present.iter().enumerate() {
            ranks[*ei][p] = Some((rank + 1) as f64);
        }
    }
    for (ei, entity) in entities.iter().enumerate() {
        let colour = ctx.palette.color(ei);
        let pixels: Vec<(f64, f64)> = ranks[ei]
            .iter()
            .enumerate()
            .filter_map(|(pi, r)| r.map(|rank| pt(plot, xdom, ydom, pi as f64, rank)))
            .collect();
        if pixels.len() >= 2 {
            let d = polyline(&pixels);
            ok(svg.path(&d, "none", &colour, 1.0))?;
        }
        for &(px, py) in &pixels {
            ok(svg.circle(px, py, (ctx.font * 0.08).max(1.1), &colour))?;
        }
        if let Some(&(lx, ly)) = pixels.last() {
            let _ = svg.text(lx + ctx.font * 0.4, ly + ctx.font * 0.3, entity);
        }
    }
    Ok(())
}

pub(crate) fn geom_errorbar(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let cy = required(cols.y, "y")?;
    for (slot, cat) in ctx.categories.iter().enumerate() {
        let members: Vec<usize> = rows
            .iter()
            .copied()
            .filter(|&r| cell_text(ctx.table, r, cx) == *cat)
            .collect();
        let vals = num_values(ctx.table, &members, cy);
        if vals.is_empty() {
            continue;
        }
        let m = stats::mean(&vals);
        let n = vals.len();
        let se = if n > 1 {
            stats::sd(&vals) / (n as f64).sqrt()
        } else {
            0.0
        };
        let half = stats::t_crit_975((n.saturating_sub(1).max(1)) as f64) * se;
        let (px, py) = pt(plot, xdom, ydom, slot as f64, m);
        let (_, py_lo) = pt(plot, xdom, ydom, slot as f64, m - half);
        let (_, py_hi) = pt(plot, xdom, ydom, slot as f64, m + half);
        let cap = ctx.font * 0.35;
        let colour = ctx.palette.color(slot);
        ok(svg.line(px, py_lo, px, py_hi, &colour))?;
        ok(svg.line(px - cap, py_lo, px + cap, py_lo, &colour))?;
        ok(svg.line(px - cap, py_hi, px + cap, py_hi, &colour))?;
        ok(svg.circle(px, py, (ctx.font * 0.1).max(1.3), &colour))?;
    }
    Ok(())
}

pub(crate) fn geom_ecdf(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let groups = group_rows(ctx.table, rows, cols.color.or(cols.fill));
    for (gi, (_, members)) in groups.iter().enumerate() {
        let mut values = num_values(ctx.table, members, cx);
        values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if values.is_empty() {
            continue;
        }
        let n = values.len() as f64;
        let mut pts: Vec<(f64, f64)> = Vec::new();
        pts.push(pt(plot, xdom, ydom, xdom.0, 0.0));
        for (i, &v) in values.iter().enumerate() {
            let p_before = i as f64 / n;
            let p_after = (i + 1) as f64 / n;
            pts.push(pt(plot, xdom, ydom, v, p_before));
            pts.push(pt(plot, xdom, ydom, v, p_after));
        }
        pts.push(pt(plot, xdom, ydom, xdom.1, 1.0));
        let d = polyline(&pts);
        let colour = ctx.palette.color(gi);
        if !d.is_empty() {
            ok(svg.path(&d, "none", &colour, 1.0))?;
        }
    }
    Ok(())
}

pub(crate) fn geom_qq(
    svg: &mut SvgDoc,
    ctx: &Ctx,
    cols: &Cols,
    rows: &[usize],
    plot: Plot,
    xdom: (f64, f64),
    ydom: (f64, f64),
) -> Res<()> {
    let cx = required(cols.x, "x")?;
    let mut values = num_values(ctx.table, rows, cx);
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = values.len();
    if n == 0 {
        return Ok(());
    }
    let q1_s = stats::quantile_sorted(&values, 0.25);
    let q3_s = stats::quantile_sorted(&values, 0.75);
    let q1_t = stats::norm_ppf(0.25);
    let q3_t = stats::norm_ppf(0.75);
    let colour = ctx.palette.color(0);
    let r = (ctx.font * 0.08).max(1.1);
    for (i, &v) in values.iter().enumerate() {
        let p = (i as f64 + 0.5) / n as f64;
        let (px, py) = pt(plot, xdom, ydom, stats::norm_ppf(p), v);
        ok(svg.circle(px, py, r, &colour))?;
    }
    if q3_t > q1_t {
        let slope = (q3_s - q1_s) / (q3_t - q1_t);
        let intercept = q1_s - slope * q1_t;
        let (ax, ay) = pt(plot, xdom, ydom, xdom.0, intercept + slope * xdom.0);
        let (bx, by) = pt(plot, xdom, ydom, xdom.1, intercept + slope * xdom.1);
        // Dashed reference: short segments.
        let steps = 24;
        for s in 0..steps {
            if s % 2 == 1 {
                continue;
            }
            let t0 = s as f64 / steps as f64;
            let t1 = (s + 1) as f64 / steps as f64;
            ok(svg.line(
                ax + (bx - ax) * t0,
                ay + (by - ay) * t0,
                ax + (bx - ax) * t1,
                ay + (by - ay) * t1,
                &ctx.theme.fg,
            ))?;
        }
    }
    Ok(())
}
