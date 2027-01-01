package com.sajjadamin.bikolpo.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

@Composable
fun OpenSourceLicensesDialog(onDismiss: () -> Unit) {
    val colors = MaterialTheme.colorScheme

    AlertDialog(
        onDismissRequest = onDismiss,
        containerColor = colors.surface,
        titleContentColor = colors.onSurface,
        textContentColor = colors.onSurfaceVariant,
        title = {
            Text(
                text = "Open Source Licenses",
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold
            )
        },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    text = "Bikolpo incorporates open-source software and datasets licensed under Apache-2.0, MIT, Mozilla Public License 2.0 (MPL-2.0), and Creative Commons (CC0 1.0 / CC-BY 4.0):",
                    fontSize = 13.sp,
                    color = colors.onSurface
                )
                Text(
                    text = "• Android Jetpack & Jetpack Compose (Apache-2.0)\n" +
                        "• Kotlin Standard Library & Coroutines (Apache-2.0)\n" +
                        "• OkHttp & Gson (Apache-2.0)\n" +
                        "• TinyASR & Silero Voice Activity Detection (Apache-2.0 / MIT)\n" +
                        "• OpenBangla / riti, okkhor & upodesh Bangla phonetic & dictionary libraries (MPL-2.0)\n" +
                        "• AI4Bharat Aksharantar curated Urdu & Hindi phonetic word lists (CC0 1.0 / CC-BY 4.0)\n" +
                        "• Rust Android bridge bindings (Apache-2.0 / MIT)",
                    fontSize = 12.sp,
                    color = colors.onSurfaceVariant,
                    lineHeight = 18.sp
                )
                Text(
                    text = "Apache-2.0 components are licensed under the Apache License, Version 2.0 (https://www.apache.org/licenses/LICENSE-2.0). MPL-2.0 components are subject to the terms of the Mozilla Public License, v. 2.0 (https://mozilla.org/MPL/2.0/). AI4Bharat Aksharantar data is used under CC0 1.0 / CC-BY 4.0 (https://creativecommons.org/licenses/by/4.0/).",
                    fontSize = 11.sp,
                    color = colors.onSurfaceVariant.copy(alpha = 0.8f),
                    lineHeight = 16.sp
                )
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) {
                Text("Close", color = colors.primary)
            }
        }
    )
}
