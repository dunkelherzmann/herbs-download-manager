package com.herbertcisneros.herbsdownloadmanager

import android.util.Log
import com.herbertcisneros.herbsdownloadmanager.core.ChecksumAlgorithm
import com.herbertcisneros.herbsdownloadmanager.core.ScenarioHost
import com.herbertcisneros.herbsdownloadmanager.core.ScenarioVar
import com.herbertcisneros.herbsdownloadmanager.core.WhenDone
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The feature tests every app runs (tests/features.scenario, docs/agents/testing.md), each command done through the
 * Android app's own model code, as its screens do. The scenario file is copied into the test APK's assets by Gradle.
 */
class FeaturesTest : Base() {
    /** The commands, as the screens and dialogs carry them out. */
    private inner class Host : ScenarioHost {
        override fun command(name: String, ids: List<ULong>, args: List<String>): String? = try {
            val c = model.settings.value.connections
            when (name) {
                "add" -> args.drop(2).forEach { model.add(it, emptyList(), args[0], null, null, c, args[1] == "start", null, false, false, null) }
                "add-as-mirrors" -> model.add(args[2], args.drop(3), args[0], null, null, c, true, null, false, false, null)
                "add-sound-only" -> args.drop(2).forEach { model.add(it, emptyList(), args[0], null, null, c, true, null, true, true, null) }
                "resume" -> model.resume(ids)
                "pause" -> model.pause(ids)
                "restart" -> model.restart(ids)
                "start-queue" -> model.startQueue()
                "stop-queue" -> model.stopQueue()
                "stop-all" -> model.stopAll()
                "delete" -> model.deleteNow(ids, false)
                "delete-files" -> model.deleteNow(ids, true)
                "add-mirror" -> { model.core.addMirrors(ids[0], args); model.refresh() }
                "rename" -> model.core.renameFile(ids[0], args[0])
                "move" -> model.core.moveFile(ids[0], args[0])
                "note" -> model.core.setNote(ids[0], args.joinToString(" "))
                "set-checksum" -> {
                    val a = ChecksumAlgorithm.entries.first { it.name.equals(args[0].replace("-", ""), true) }
                    model.core.setChecksum(ids[0], a, args[1])?.let { throw IllegalArgumentException(it) }
                }
                // Android can't sleep or shut down the phone: the core's word that the queue is done stands in.
                "cancel-when-done" -> {
                    val done = model.core.takeQueueDone()
                    val want = WhenDone.entries.first { it.name.replace("_", "").equals(args[0].replace("-", ""), true) }
                    if (done != want) throw IllegalStateException("the queue isn't done with ${args[0]} to do ($done)")
                }
                else -> throw IllegalArgumentException("no command $name")
            }
            model.refresh()
            null
        } catch (e: Exception) {
            e.message ?: e.toString()
        }
    }

    @Test fun theFeatureScenarioPassesInTheAndroidApp() {
        val script = androidx.test.platform.app.InstrumentationRegistry.getInstrumentation().context.assets.open("features.scenario").bufferedReader().readText()
        val vars = listOf(
            ScenarioVar("L", L), ScenarioVar("M1", M1), ScenarioVar("M2", arg("M2")), ScenarioVar("F", arg("F")),
            ScenarioVar("DL", dl.path), ScenarioVar("SMALL_SHA256", arg("SMALL_SHA256")),
        )
        val report = model.core.runScenario(Host(), script, vars)
        report.lines().forEach { Log.i("HDMFEATURES", it) }
        assertTrue(report, report.contains(" 0 failed") && !report.contains("FAIL "))
    }
}
