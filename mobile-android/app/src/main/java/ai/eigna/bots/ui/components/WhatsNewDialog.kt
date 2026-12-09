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
import ai.eigna.bots.core.FeatureSpotlight
import ai.eigna.bots.ui.theme.LocalEignaColors

/**
 * Compact Minor/Major Feature Update Spotlight modal.
 * Displays the crisp 16:9 hero visual, headline, highlights, and dismiss CTA.
 * Never shown on patch hotfixes and never rendered behind the mandatory sign-in gate.
 */
@Composable
fun WhatsNewDialog(
    spotlight: FeatureSpotlight,
    onDismiss: () -> Unit,
    onOpenChangelog: () -> Unit,
) {
    val colors = LocalEignaColors.current
    val heroRes = if (spotlight.version == "0.19.0") {
        R.drawable.whats_new_v0190_hero
    } else {
        R.drawable.whats_new_v0180_hero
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
                        contentDescription = spotlight.headline,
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
                            contentDescription = "Close",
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
                        text = spotlight.eyebrow,
                        background = colors.infoBg,
                        foreground = colors.infoInk,
                    )
                    Text(
                        text = spotlight.headline,
                        style = MaterialTheme.typography.titleLarge,
                        color = colors.ink,
                    )
                    Text(
                        text = spotlight.summary,
                        style = MaterialTheme.typography.bodyMedium,
                        color = colors.soft,
                    )

                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        spotlight.highlights.forEach { item ->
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
                                    text = item.title,
                                    style = MaterialTheme.typography.titleMedium,
                                    color = colors.ink,
                                )
                                Text(
                                    text = item.detail,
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
                            Text("Full changelog", color = colors.muted)
                        }
                        Button(
                            onClick = onDismiss,
                            colors = ButtonDefaults.buttonColors(
                                containerColor = colors.accent,
                                contentColor = colors.accentInk,
                            ),
                            shape = RoundedCornerShape(12.dp),
                        ) {
                            Text(spotlight.primaryCtaLabel)
                        }
                    }
                }
            }
        }
    }
}
