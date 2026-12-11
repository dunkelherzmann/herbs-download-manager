package com.herbertcisneros.herbsdownloadmanager

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.isRoot

/**
 * Every node of every window (screen, menus, dialogs, sheets) that shows text, has a label or acts: role, label,
 * text, whether it's enabled, and its place and size on the screen in dp (the design check judges spacing from it).
 */
fun controlsOnScreen(rule: androidx.compose.ui.test.junit4.ComposeTestRule, density: Float): String {
    val out = org.json.JSONArray()
    fun walk(n: SemanticsNode) {
        val c = n.config
        val label = c.getOrNull(SemanticsProperties.ContentDescription)?.joinToString(" ")
        val text = (c.getOrNull(SemanticsProperties.Text).orEmpty() + listOfNotNull(c.getOrNull(SemanticsProperties.EditableText)))
            .joinToString(" ") { it.text }.ifEmpty { null }
        val role = c.getOrNull(SemanticsProperties.Role)?.toString()
        val acts = c.contains(SemanticsActions.OnClick)
        if (label != null || text != null || role != null || acts) {
            val p = n.positionOnScreen
            out.put(org.json.JSONObject().apply {
                put("role", role ?: if (acts) "Clickable" else "Text")
                label?.let { put("label", it) }
                text?.let { put("text", it) }
                put("enabled", !c.contains(SemanticsProperties.Disabled))
                c.getOrNull(SemanticsProperties.TestTag)?.let { put("tag", it) }
                // What TalkBack says of its state, and the name of its long-press action.
                c.getOrNull(SemanticsProperties.StateDescription)?.let { put("state", it) }
                c.getOrNull(SemanticsActions.OnLongClick)?.label?.let { put("longPress", it) }
                put("x", Math.round(p.x / density)); put("y", Math.round(p.y / density))
                put("width", Math.round(n.size.width / density)); put("height", Math.round(n.size.height / density))
            })
        }
        n.children.forEach { walk(it) }
    }
    rule.onAllNodes(isRoot()).fetchSemanticsNodes().forEach { walk(it) }
    return out.toString(1)
}
