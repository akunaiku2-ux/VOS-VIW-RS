use bibsna_core::{
    BibSnaEngine, EngineConfig, EngineConfigError, ANDROID_MAX_RAYON_THREADS, MAX_RAYON_THREADS,
};

#[test]
fn explicit_pool_controls_nested_rayon_work() {
    let engine = BibSnaEngine::with_config(EngineConfig {
        rayon_threads: Some(2),
        ..EngineConfig::default()
    })
    .expect("two-worker pool should build");

    assert_eq!(engine.job_pool_size(), 2);
    assert_eq!(engine.run_in_pool(rayon::current_num_threads), 2);
}

#[test]
fn android_mode_caps_explicit_and_default_pools() {
    let explicit = BibSnaEngine::with_config(EngineConfig {
        rayon_threads: Some(8),
        android_mode: true,
        ..EngineConfig::default()
    })
    .expect("Android mode should cap an explicit request");
    assert_eq!(explicit.job_pool_size(), ANDROID_MAX_RAYON_THREADS);
    assert_eq!(
        explicit.run_in_pool(rayon::current_num_threads),
        ANDROID_MAX_RAYON_THREADS
    );

    let automatic = BibSnaEngine::with_config(EngineConfig {
        android_mode: true,
        ..EngineConfig::default()
    })
    .expect("Android default pool should build");
    assert!(automatic.job_pool_size() <= ANDROID_MAX_RAYON_THREADS);
    assert!(automatic.job_pool_size() >= 1);
}

#[test]
fn invalid_and_excessive_thread_counts_are_structured_errors() {
    let zero = BibSnaEngine::with_config(EngineConfig {
        rayon_threads: Some(0),
        ..EngineConfig::default()
    });
    assert!(matches!(zero, Err(EngineConfigError::InvalidThreadCount)));

    let excessive = BibSnaEngine::with_config(EngineConfig {
        rayon_threads: Some(MAX_RAYON_THREADS + 1),
        ..EngineConfig::default()
    });
    assert!(matches!(
        excessive,
        Err(EngineConfigError::ThreadCountExceeded(value)) if value == MAX_RAYON_THREADS + 1
    ));
}

#[test]
fn legacy_constructors_keep_global_pool_behavior() {
    let engine = BibSnaEngine::new();
    assert!(engine.config().rayon_threads.is_none());
    assert_eq!(engine.job_pool_size(), rayon::current_num_threads());
}
