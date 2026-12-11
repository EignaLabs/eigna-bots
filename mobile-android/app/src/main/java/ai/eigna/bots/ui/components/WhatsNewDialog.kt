package ai.eigna.bots.ui.components

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import ai.eigna.bots.R
import ai.eigna.bots.core.AppLanguage
import ai.eigna.bots.core.FeatureSpotlight
import ai.eigna.bots.core.I18n
import ai.eigna.bots.ui.theme.LocalEignaColors

/**
 * Compact Minor/Major Feature Update Spotlight modal.
 * Displays the crisp 16:9 hero visual, headline, highlights, and dismiss CTA.
 * Never shown on patch hotfixes and never rendered behind the mandatory sign-in gate.
 */
@Composable
fun WhatsNewDialog(
    spotlight: FeatureSpotlight,
    language: AppLanguage = AppLanguage.EN,
    onDismiss: () -> Unit,
    onOpenChangelog: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val isV021 = spotlight.version == "0.21.0"
    val eyebrow = if (isV021) I18n.t(language, "spotlight.eyebrow") else spotlight.eyebrow
    val headline = if (isV021) I18n.t(language, "spotlight.headline") else spotlight.headline
    val summary = if (isV021) I18n.t(language, "spotlight.summary") else spotlight.summary
    val ctaLabel = if (isV021) I18n.t(language, "spotlight.gotIt") else spotlight.primaryCtaLabel
    val heroRes = when (spotlight.version) {
        "0.24.0" -> R.drawable.whats_new_v0240_hero
        "0.23.0" -> R.drawable.whats_new_v0230_hero
        "0.22.0" -> R.drawable.whats_new_v0220_hero
        "0.21.0" -> R.drawable.whats_new_v0210_hero
        "0.20.0" -> R.drawable.whats_new_v0200_hero
        "0.19.0" -> R.drawable.whats_new_v0190_hero
        else -> R.drawable.whats_new_v0180_hero
    }
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 24.dp),
            shape = RoundedCornerShape(22.dp),
            color = colors.surface1,
            tonalElevation = 0.dp,
        ) {
            Column(
                modifier = Modifier
                    .border(1.dp, colors.hairlineStrong, RoundedCornerShape(22.dp))
                    .verticalScroll(rememberScrollState()),
            ) {
                Box(modifier = Modifier.fillMaxWidth()) {
                    Image(
                        painter = painterResource(id = heroRes),
                        contentDescription = headline,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier
                            .fillMaxWidth()
                            .aspectRatio(16f / 9f)
                            .clip(RoundedCornerShape(topStart = 22.dp, topEnd = 22.dp)),
                    )
                    IconButton(
                        onClick = onDismiss,
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .padding(10.dp)
                            .size(32.dp)
                            .clip(CircleShape)
                            .background(colors.canvas.copy(alpha = 0.78f)),
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = I18n.t(language, "common.close"),
                            tint = colors.ink,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }

                Column(
                    modifier = Modifier.padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    StatusPill(
                        text = eyebrow,
                        background = colors.infoBg,
                        foreground = colors.infoInk,
                    )
                    Text(
                        text = headline,
                        style = MaterialTheme.typography.titleLarge,
                        color = colors.ink,
                    )
                    Text(
                        text = summary,
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.soft,
                    )

                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        spotlight.highlights.forEachIndexed { idx, item ->
                            val itemTitle = if (isV021) {
                                when (idx) {
                                    0 -> I18n.t(language, "spotlight.h1Title")
                                    1 -> I18n.t(language, "spotlight.h2Title")
                                    2 -> I18n.t(language, "spotlight.h3Title")
                                    3 -> I18n.t(language, "spotlight.h4Title")
                                    else -> item.title
                                }
                            } else {
                                item.title
                            }
                            val itemDetail = if (isV021) {
                                when (idx) {
                                    0 -> I18n.t(language, "spotlight.h1Detail")
                                    1 -> I18n.t(language, "spotlight.h2Detail")
                                    2 -> I18n.t(language, "spotlight.h3Detail")
                                    3 -> I18n.t(language, "spotlight.h4Detail")
                                    else -> item.detail
                                }
                            } else {
                                item.detail
                            }
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(colors.surface2)
                                    .border(1.dp, colors.hairline, RoundedCornerShape(12.dp))
                                    .padding(12.dp),
                                verticalArrangement = Arrangement.spacedBy(3.dp),
                            ) {
                                Text(
                                    text = itemTitle,
                                    style = MaterialTheme.typography.titleMedium,
                                    color = colors.ink,
                                )
                                Text(
                                    text = itemDetail,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = colors.muted,
                                )
                            }
                        }
                    }

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 4.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        TextButton(onClick = {
                            onDismiss()
                            onOpenChangelog()
                        }) {
                            Text(I18n.t(language, "spotlight.viewChangelog"), color = colors.muted)
                        }
                        Button(
                            onClick = onDismiss,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = colors.accent,
                                contentColor = colors.accentInk,
                            ),
                            shape = RoundedCornerShape(12.dp),
                        ) {
                            Text(ctaLabel)
                        }
                    }
                }
            }
        }
    }
}
