package com.sajjadamin.bikolpo.ime

import android.graphics.BitmapFactory
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sajjadamin.bikolpo.core.clipboard.ClipType
import com.sajjadamin.bikolpo.core.clipboard.ClipboardHistoryStore
import com.sajjadamin.bikolpo.core.clipboard.ClipboardItem
import com.sajjadamin.bikolpo.ui.theme.LocalKeyboardPalette
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

@Composable
fun ClipboardPanelUi(
    items: List<ClipboardItem>,
    resolveImageFile: (ClipboardItem) -> File?,
    inlineNotice: String?,
    onPasteItem: (ClipboardItem) -> Unit,
    onTogglePin: (ClipboardItem) -> Unit,
    onDeleteItem: (ClipboardItem) -> Unit,
    onClearRecent: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier
) {
    val palette = LocalKeyboardPalette.current
    var activeActionItem by remember { mutableStateOf<ClipboardItem?>(null) }
    var confirmDeleteItem by remember { mutableStateOf<ClipboardItem?>(null) }
    var confirmClearRecent by remember { mutableStateOf(false) }

    val hasUnpinned = remember(items) { items.any { !it.isPinned } }

    Box(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(palette.canvasSurface)
            .border(1.dp, palette.canvasBorder, RoundedCornerShape(14.dp))
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 10.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            // Compact Header
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(30.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Icon(
                        imageVector = Icons.Rounded.ContentPaste,
                        contentDescription = null,
                        tint = palette.textSecondary,
                        modifier = Modifier.size(16.dp)
                    )
                    Text(
                        text = "Clipboard",
                        color = palette.textPrimary,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    if (hasUnpinned) {
                        Box(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(palette.functionKeySurface)
                                .clickable {
                                    activeActionItem = null
                                    confirmDeleteItem = null
                                    confirmClearRecent = true
                                }
                                .padding(horizontal = 9.dp, vertical = 4.dp)
                        ) {
                            Text(
                                text = "Clear Recent",
                                color = palette.textSecondary,
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.Medium
                            )
                        }
                    }

                    Box(
                        modifier = Modifier
                            .size(26.dp)
                            .clip(CircleShape)
                            .background(palette.functionKeySurface)
                            .clickable(onClick = onClose),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = "Close",
                            tint = palette.textSecondary,
                            modifier = Modifier.size(15.dp)
                        )
                    }
                }
            }

            if (inlineNotice != null) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(8.dp))
                        .background(palette.warnAmber.copy(alpha = 0.16f))
                        .border(0.75.dp, palette.warnAmber.copy(alpha = 0.45f), RoundedCornerShape(8.dp))
                        .padding(horizontal = 10.dp, vertical = 6.dp)
                ) {
                    Text(
                        text = inlineNotice,
                        color = palette.textPrimary,
                        fontSize = 12.sp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }

            if (items.isEmpty()) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = "Copied text, links, and images will appear here",
                        color = palette.textMuted,
                        fontSize = 13.sp,
                        textAlign = TextAlign.Center
                    )
                }
            } else {
                LazyVerticalStaggeredGrid(
                    columns = StaggeredGridCells.Fixed(2),
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f),
                    contentPadding = PaddingValues(bottom = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalItemSpacing = 8.dp
                ) {
                    items(items, key = { it.id }) { item ->
                        ClipboardGridCard(
                            item = item,
                            imageFile = if (item.type == ClipType.IMAGE) resolveImageFile(item) else null,
                            onTap = { onPasteItem(item) },
                            onLongPress = {
                                confirmClearRecent = false
                                confirmDeleteItem = null
                                activeActionItem = item
                            }
                        )
                    }
                }
            }
        }

        // Inline item action menu (no AlertDialog / PopupWindow inside InputMethodService)
        val actionTarget = activeActionItem
        if (actionTarget != null) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.Black.copy(alpha = 0.42f))
                    .clickable(onClick = { activeActionItem = null }),
                contentAlignment = Alignment.Center
            ) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth(0.84f)
                        .clip(RoundedCornerShape(14.dp))
                        .background(palette.keySurface)
                        .border(1.dp, palette.keyBorder, RoundedCornerShape(14.dp))
                        .clickable(enabled = false, onClick = {})
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    val previewLabel = when (actionTarget.type) {
                        ClipType.IMAGE -> "Copied image"
                        else -> actionTarget.text.trim()
                    }
                    Text(
                        text = previewLabel,
                        color = palette.textSecondary,
                        fontSize = 12.sp,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        OutlinedButton(
                            onClick = {
                                onTogglePin(actionTarget)
                                activeActionItem = null
                            },
                            modifier = Modifier.weight(1f),
                            shape = RoundedCornerShape(10.dp),
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.PushPin,
                                contentDescription = null,
                                modifier = Modifier.size(15.dp)
                            )
                            Spacer(modifier = Modifier.width(4.dp))
                            Text(
                                text = if (actionTarget.isPinned) "Unpin" else "Pin",
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium
                            )
                        }

                        Button(
                            onClick = {
                                confirmDeleteItem = actionTarget
                                activeActionItem = null
                            },
                            modifier = Modifier.weight(1f),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = palette.recordingRed,
                                contentColor = palette.onRecordingRed
                            ),
                            shape = RoundedCornerShape(10.dp),
                            contentPadding = PaddingValues(horizontal = 8.dp, vertical = 6.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.DeleteOutline,
                                contentDescription = null,
                                modifier = Modifier.size(15.dp)
                            )
                            Spacer(modifier = Modifier.width(4.dp))
                            Text(
                                text = "Delete",
                                fontSize = 12.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                    }

                    TextButton(
                        onClick = { activeActionItem = null },
                        modifier = Modifier.align(Alignment.End),
                        contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp)
                    ) {
                        Text("Cancel", color = palette.textSecondary, fontSize = 12.sp)
                    }
                }
            }
        }

        // Inline delete confirmation overlay
        val deleteTarget = confirmDeleteItem
        if (deleteTarget != null) {
            InlineConfirmOverlay(
                title = "Delete this item?",
                subtitle = null,
                confirmLabel = "Delete",
                confirmColor = palette.recordingRed,
                confirmContentColor = palette.onRecordingRed,
                onConfirm = {
                    onDeleteItem(deleteTarget)
                    confirmDeleteItem = null
                },
                onCancel = { confirmDeleteItem = null }
            )
        }

        // Inline clear recent confirmation overlay
        if (confirmClearRecent) {
            InlineConfirmOverlay(
                title = "Clear recent items?",
                subtitle = "Pinned items will stay saved",
                confirmLabel = "Clear",
                confirmColor = palette.recordingRed,
                confirmContentColor = palette.onRecordingRed,
                onConfirm = {
                    onClearRecent()
                    confirmClearRecent = false
                },
                onCancel = { confirmClearRecent = false }
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun ClipboardGridCard(
    item: ClipboardItem,
    imageFile: File?,
    onTap: () -> Unit,
    onLongPress: () -> Unit
) {
    val palette = LocalKeyboardPalette.current
    var thumbnail by remember(item.id, imageFile?.path) { mutableStateOf<ImageBitmap?>(null) }

    LaunchedEffect(item.id, imageFile?.path, imageFile?.length()) {
        thumbnail = if (item.type == ClipType.IMAGE && imageFile != null && imageFile.exists()) {
            withContext(Dispatchers.IO) {
                decodeDownscaledThumbnail(imageFile, maxPx = 320)
            }
        } else {
            null
        }
    }

    val cardModifier = if (item.type == ClipType.IMAGE) {
        Modifier
            .fillMaxWidth()
            .heightIn(min = 72.dp, max = 120.dp)
            .aspectRatio(1.35f)
    } else {
        Modifier
            .fillMaxWidth()
            .heightIn(min = 40.dp)
    }

    Box(
        modifier = cardModifier
            .clip(RoundedCornerShape(10.dp))
            .background(palette.keySurface)
            .border(
                width = if (item.isPinned) 1.dp else 0.75.dp,
                color = if (item.isPinned) palette.accent.copy(alpha = 0.55f) else palette.keyBorder,
                shape = RoundedCornerShape(10.dp)
            )
            .combinedClickable(
                onClick = onTap,
                onLongClick = onLongPress
            )
    ) {
        if (item.type == ClipType.IMAGE) {
            val bmp = thumbnail
            if (bmp != null) {
                Image(
                    bitmap = bmp,
                    contentDescription = "Copied image",
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize()
                )
            } else {
                Box(
                    modifier = Modifier.fillMaxSize(),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = "Image",
                        color = palette.textMuted,
                        fontSize = 12.sp
                    )
                }
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Text(
                    text = item.text.trim(),
                    color = palette.textPrimary,
                    fontSize = 12.5.sp,
                    lineHeight = 16.sp,
                    maxLines = 4,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(end = if (item.isPinned) 14.dp else 0.dp)
                )
                if (item.type == ClipType.LINK) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(3.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Link,
                            contentDescription = "Link",
                            tint = palette.accent,
                            modifier = Modifier.size(12.dp)
                        )
                        Text(
                            text = "Link",
                            color = palette.accent,
                            fontSize = 10.5.sp,
                            fontWeight = FontWeight.Medium
                        )
                    }
                }
            }
        }

        if (item.isPinned) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(4.dp)
                    .size(18.dp)
                    .clip(CircleShape)
                    .background(palette.accent.copy(alpha = 0.88f)),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Rounded.PushPin,
                    contentDescription = "Pinned",
                    tint = palette.onAccent,
                    modifier = Modifier.size(11.dp)
                )
            }
        }
    }
}

@Composable
private fun InlineConfirmOverlay(
    title: String,
    subtitle: String?,
    confirmLabel: String,
    confirmColor: Color,
    confirmContentColor: Color,
    onConfirm: () -> Unit,
    onCancel: () -> Unit
) {
    val palette = LocalKeyboardPalette.current
    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.45f))
            .clickable(onClick = onCancel),
        contentAlignment = Alignment.Center
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth(0.84f)
                .clip(RoundedCornerShape(14.dp))
                .background(palette.keySurface)
                .border(1.dp, palette.keyBorder, RoundedCornerShape(14.dp))
                .clickable(enabled = false, onClick = {})
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(
                    text = title,
                    color = palette.textPrimary,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.SemiBold
                )
                if (!subtitle.isNullOrEmpty()) {
                    Text(
                        text = subtitle,
                        color = palette.textSecondary,
                        fontSize = 12.sp
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End,
                verticalAlignment = Alignment.CenterVertically
            ) {
                TextButton(
                    onClick = onCancel,
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                ) {
                    Text("Cancel", color = palette.textSecondary, fontSize = 12.5.sp)
                }
                Spacer(modifier = Modifier.width(6.dp))
                Button(
                    onClick = onConfirm,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = confirmColor,
                        contentColor = confirmContentColor
                    ),
                    shape = RoundedCornerShape(10.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    Text(
                        text = confirmLabel,
                        fontSize = 12.5.sp,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
        }
    }
}

private fun decodeDownscaledThumbnail(file: File, maxPx: Int): ImageBitmap? {
    return try {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.absolutePath, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val opts = BitmapFactory.Options().apply {
            inSampleSize = ClipboardHistoryStore.computeSampleSize(
                bounds.outWidth,
                bounds.outHeight,
                maxPx
            )
        }
        BitmapFactory.decodeFile(file.absolutePath, opts)?.asImageBitmap()
    } catch (_: Exception) {
        null
    }
}
