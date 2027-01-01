package com.sajjadamin.bikolpo.ime

import android.view.HapticFeedbackConstants
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sajjadamin.bikolpo.core.emoji.EmojiCatalog
import com.sajjadamin.bikolpo.core.emoji.EmojiCategory
import com.sajjadamin.bikolpo.core.emoji.EmojiEntry
import com.sajjadamin.bikolpo.ui.theme.LocalKeyboardPalette

@Composable
fun EmojiPanelUi(
    returnLabel: String,
    recentEmojis: List<String>,
    hapticEnabled: Boolean,
    onEmojiClick: (String) -> Unit,
    onBackspace: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val view = LocalView.current
    val palette = LocalKeyboardPalette.current
    val catalog = remember(context) { EmojiCatalog.loadCategories(context) }

    var selectedCategory by remember { mutableStateOf(EmojiCategory.RECENT) }
    var skinToneTarget by remember { mutableStateOf<String?>(null) }

    val displayedEntries = remember(selectedCategory, recentEmojis, catalog) {
        if (selectedCategory == EmojiCategory.RECENT) {
            val source = if (recentEmojis.isNotEmpty()) recentEmojis else EmojiCatalog.STARTER_RECENT
            source.map { EmojiEntry(emoji = it, categoryId = EmojiCategory.RECENT.id, supportsSkinTone = false) }
        } else {
            catalog[selectedCategory.id].orEmpty()
        }
    }

    Box(modifier = modifier.fillMaxSize()) {
        Column(
            modifier = Modifier.fillMaxSize(),
            verticalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            // Top category tab strip
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(38.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(palette.canvasSurface)
                    .border(0.75.dp, palette.canvasBorder, RoundedCornerShape(10.dp))
                    .padding(horizontal = 4.dp, vertical = 3.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically
            ) {
                EmojiCategory.entries.forEach { category ->
                    val selected = category == selectedCategory
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(32.dp)
                            .clip(RoundedCornerShape(8.dp))
                            .background(if (selected) palette.actionContainer else Color.Transparent)
                            .clickable {
                                if (hapticEnabled) {
                                    view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                                }
                                skinToneTarget = null
                                selectedCategory = category
                            },
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = category.iconEmoji,
                            fontSize = 17.sp,
                            textAlign = TextAlign.Center
                        )
                    }
                }
            }

            // Emoji grid
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .clip(RoundedCornerShape(10.dp))
                    .background(palette.canvasSurface.copy(alpha = 0.65f))
                    .border(0.5.dp, palette.canvasBorder, RoundedCornerShape(10.dp))
            ) {
                LazyVerticalGrid(
                    columns = GridCells.Fixed(7),
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(horizontal = 6.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(2.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    items(
                        items = displayedEntries,
                        key = { "${it.categoryId}_${it.emoji}" }
                    ) { entry ->
                        Box(
                            modifier = Modifier
                                .height(42.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .pointerInput(entry.emoji, entry.supportsSkinTone) {
                                    detectTapGestures(
                                        onTap = {
                                            skinToneTarget = null
                                            onEmojiClick(entry.emoji)
                                        },
                                        onLongPress = {
                                            if (entry.supportsSkinTone) {
                                                if (hapticEnabled) {
                                                    view.performHapticFeedback(
                                                        HapticFeedbackConstants.LONG_PRESS
                                                    )
                                                }
                                                skinToneTarget = entry.emoji
                                            }
                                        }
                                    )
                                },
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = entry.emoji,
                                fontSize = 24.sp,
                                textAlign = TextAlign.Center
                            )
                        }
                    }
                }
            }

            // Bottom bar: [ABC / Voice] [Category title] [⌫]
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                KeyCapBox(
                    modifier = Modifier
                        .width(82.dp)
                        .height(44.dp),
                    containerColor = palette.functionKeySurface,
                    onTap = {
                        skinToneTarget = null
                        onClose()
                    }
                ) {
                    Text(
                        text = returnLabel,
                        color = palette.textPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier.align(Alignment.Center)
                    )
                }

                Box(
                    modifier = Modifier
                        .weight(1f)
                        .height(44.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = selectedCategory.label,
                        color = palette.textMuted,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.Medium
                    )
                }

                RepeatBackspaceKey(
                    modifier = Modifier
                        .width(72.dp)
                        .height(44.dp),
                    onBackspace = onBackspace
                )
            }
        }

        // Inline skin-tone picker overlay inside root Box (never uses PopupWindow)
        val target = skinToneTarget
        if (target != null) {
            val variants = remember(target) { EmojiCatalog.skinToneVariants(target) }
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.22f))
                    .pointerInput(Unit) {
                        detectTapGestures(onTap = { skinToneTarget = null })
                    },
                contentAlignment = Alignment.Center
            ) {
                Row(
                    modifier = Modifier
                        .shadow(8.dp, RoundedCornerShape(14.dp))
                        .clip(RoundedCornerShape(14.dp))
                        .background(palette.keySurface)
                        .border(1.dp, palette.keyBorder, RoundedCornerShape(14.dp))
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    variants.forEach { variant ->
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .clickable {
                                    skinToneTarget = null
                                    onEmojiClick(variant)
                                }
                                .padding(horizontal = 8.dp, vertical = 6.dp),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = variant,
                                fontSize = 26.sp
                            )
                        }
                    }
                }
            }
        }
    }
}
