package dev.kumo.mobile.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.kumo.mobile.core.UserWeights
import dev.kumo.mobile.ui.theme.KumoCloud
import dev.kumo.mobile.ui.theme.KumoDeep
import dev.kumo.mobile.ui.theme.KumoInk

/**
 * Portrait-phone friendly editor for Kumo's 10 backend gate & priority weights.
 *
 * Every weight is rendered one-per-row: a high contrast dark label on the left and a
 * compact decimal input on the right, so nothing ever wraps or overlaps on narrow screens.
 */
@Composable
fun WeightsSettingsCard(
    weights: UserWeights,
    onSaveWeights: (UserWeights) -> Unit,
    onResetWeights: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var local by remember(weights) { mutableStateOf(weights) }
    LaunchedEffect(weights) { local = weights }

    GlassCard(modifier = modifier, contentPadding = PaddingValues(14.dp)) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Text(
                text = "Backend Gate & Priority Weights",
                color = KumoInk,
                fontWeight = FontWeight.Bold,
                fontSize = 17.sp,
            )
            Text(
                text = "Synced per user across Desktop & Android",
                color = KumoInk.copy(alpha = 0.72f),
                fontSize = 12.5.sp,
            )

            Spacer(Modifier.height(4.dp))

            SectionHeader("Gate Router")
            WeightRow(
                label = "Importance weight",
                value = local.importanceWeight,
                onValueChange = { local = local.copy(importanceWeight = it) },
            )
            WeightRow(
                label = "Time-of-work weight",
                value = local.timeOfWorkWeight,
                onValueChange = { local = local.copy(timeOfWorkWeight = it) },
            )
            WeightRow(
                label = "Deadline weight",
                value = local.deadlineWeight,
                onValueChange = { local = local.copy(deadlineWeight = it) },
            )
            WeightRow(
                label = "Work threshold",
                value = local.threshWork,
                onValueChange = { local = local.copy(threshWork = it) },
            )

            Spacer(Modifier.height(4.dp))

            SectionHeader("Work List Priority")
            WeightRow(
                label = "Importance exponent",
                value = local.importanceExponent,
                onValueChange = { local = local.copy(importanceExponent = it) },
            )
            WeightRow(
                label = "Pressure component",
                value = local.pressureComponent,
                onValueChange = { local = local.copy(pressureComponent = it) },
            )
            WeightRow(
                label = "Deadline buffer (hrs)",
                value = local.deadlineBuffer,
                onValueChange = { local = local.copy(deadlineBuffer = it) },
            )

            Spacer(Modifier.height(4.dp))

            SectionHeader("Slack List Priority")
            WeightRow(
                label = "Enjoyment weight",
                value = local.enjoymentWeight,
                onValueChange = { local = local.copy(enjoymentWeight = it) },
            )
            WeightRow(
                label = "Slack deadline weight",
                value = local.slackDeadlineWeight,
                onValueChange = { local = local.copy(slackDeadlineWeight = it) },
            )
            WeightRow(
                label = "Deadline cap (hrs)",
                value = local.deadlineCap,
                onValueChange = { local = local.copy(deadlineCap = it) },
            )

            Spacer(Modifier.height(10.dp))

            Button(
                onClick = { onSaveWeights(local) },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp),
                shape = RoundedCornerShape(12.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = KumoDeep,
                    contentColor = KumoCloud,
                ),
            ) {
                Text(
                    text = "Save & Recalculate",
                    fontWeight = FontWeight.Bold,
                    fontSize = 14.5.sp,
                    color = KumoCloud,
                )
            }

            OutlinedButton(
                onClick = onResetWeights,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(44.dp),
                shape = RoundedCornerShape(12.dp),
                border = BorderStroke(1.2.dp, KumoDeep.copy(alpha = 0.5f)),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = Color.White.copy(alpha = 0.85f),
                    contentColor = KumoInk,
                ),
            ) {
                Text(
                    text = "Reset Defaults",
                    fontWeight = FontWeight.Bold,
                    fontSize = 14.5.sp,
                    color = KumoInk,
                )
            }
        }
    }
}

@Composable
private fun SectionHeader(title: String) {
    Text(
        text = title,
        color = KumoDeep,
        fontWeight = FontWeight.Bold,
        fontSize = 14.5.sp,
        modifier = Modifier.padding(top = 4.dp, bottom = 1.dp),
    )
}

@Composable
private fun WeightRow(
    label: String,
    value: Double,
    onValueChange: (Double) -> Unit,
) {
    var text by remember(value) { mutableStateOf(value.toString()) }
    LaunchedEffect(value) { text = value.toString() }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = label,
            color = KumoInk,
            fontSize = 14.sp,
            modifier = Modifier.weight(1f),
        )
        Spacer(Modifier.width(10.dp))
        OutlinedTextField(
            value = text,
            onValueChange = { raw ->
                text = raw
                raw.toDoubleOrNull()?.let(onValueChange)
            },
            modifier = Modifier.width(104.dp),
            singleLine = true,
            textStyle = androidx.compose.ui.text.TextStyle(
                fontSize = 13.sp,
                color = KumoInk,
                fontWeight = FontWeight.SemiBold,
            ),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            shape = RoundedCornerShape(10.dp),
            colors = OutlinedTextFieldDefaults.colors(
                focusedTextColor = KumoInk,
                unfocusedTextColor = KumoInk,
                cursorColor = KumoDeep,
                focusedContainerColor = Color.White.copy(alpha = 0.92f),
                unfocusedContainerColor = Color.White.copy(alpha = 0.92f),
                focusedBorderColor = KumoDeep,
                unfocusedBorderColor = KumoDeep.copy(alpha = 0.35f),
            ),
        )
    }
}
