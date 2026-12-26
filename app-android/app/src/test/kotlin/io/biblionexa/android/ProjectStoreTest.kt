package io.biblionexa.android

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class ProjectStoreTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val papers = """[{"id":"p1","title":"Alpha"},{"id":"p2","title":"Beta"}]"""

    @Test
    fun sanitizeKeepsSafeCharsAndFallsBack() {
        assertEquals("a_b_c", ProjectStore.sanitizeName("  a/b:c  "))
        assertEquals("project", ProjectStore.sanitizeName("   "))
        assertEquals("x".repeat(60), ProjectStore.sanitizeName("x".repeat(80)))
        assertEquals("Riset 2026-1_final", ProjectStore.sanitizeName("Riset 2026-1_final"))
    }

    @Test
    fun saveLoadRoundTripKeepsPapers() {
        val dir = tmp.newFolder("projects")
        val file = ProjectStore.save(dir, "Riset", papers)
        assertEquals("Riset.json", file.name)
        val loaded = ProjectStore.load(file)
        assertEquals("Riset", loaded.name)
        assertEquals(papers.replace(" ", ""), loaded.papersJson.replace(" ", ""))
        assertFalse(File(dir, "Riset.json.tmp").exists())
    }

    @Test
    fun nameCollisionGetsSuffix() {
        val dir = tmp.newFolder("projects")
        ProjectStore.save(dir, "Riset", papers)
        val second = ProjectStore.save(dir, "Riset", papers)
        assertEquals("Riset (2).json", second.name)
        assertEquals(listOf("Riset", "Riset (2)"), ProjectStore.list(dir).map { it.stem })
    }

    @Test
    fun listOnlyJsonAndSortedByName() {
        val dir = tmp.newFolder("projects")
        ProjectStore.save(dir, "beta", papers)
        ProjectStore.save(dir, "alpha", papers)
        File(dir, "notes.txt").writeText("x")
        assertEquals(listOf("alpha", "beta"), ProjectStore.list(dir).map { it.stem })
    }

    @Test
    fun duplicateCreatesCopy() {
        val dir = tmp.newFolder("projects")
        val original = ProjectStore.save(dir, "Riset", papers)
        val copy = ProjectStore.duplicate(dir, original)
        assertEquals("Riset copy.json", copy.name)
        assertEquals(ProjectStore.load(original).papersJson, ProjectStore.load(copy).papersJson)
    }

    @Test
    fun deleteThenLoadReportsNotFound() {
        val dir = tmp.newFolder("projects")
        val file = ProjectStore.save(dir, "Riset", papers)
        ProjectStore.delete(file)
        val error = assertThrows(ProjectException::class.java) { ProjectStore.load(file) }
        assertEquals(ProjectStore.NOT_FOUND, error.reason)
        val again = assertThrows(ProjectException::class.java) { ProjectStore.delete(file) }
        assertEquals(ProjectStore.NOT_FOUND, again.reason)
    }

    @Test
    fun missingFolderListsEmpty() {
        val dir = File(tmp.root, "absent")
        assertTrue(ProjectStore.list(dir).isEmpty())
    }
}
