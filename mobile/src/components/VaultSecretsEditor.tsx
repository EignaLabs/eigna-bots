import React, { useState } from "react";
import {
  ActivityIndicator,
  Pressable,
  StyleSheet,
  Text,
  TextInput,
  View,
} from "react-native";
import Svg, { Circle, Path } from "react-native-svg";
import {
  validateVaultSecretKey,
  validateVaultSecretValue,
} from "../lib/cloudVms";
import { FONTS, RADII } from "../theme/tokens";
import { useTheme } from "../theme/ThemeContext";

interface VaultSecretsEditorProps {
  secrets: Record<string, string>;
  syncing?: boolean;
  syncLabel?: string;
  onSaveSecret: (key: string, value: string) => Promise<void> | void;
  onDeleteSecret: (key: string) => Promise<void> | void;
  onSyncSecrets?: () => Promise<void> | void;
}

const EyeIcon: React.FC<{ revealed: boolean; color: string }> = ({
  revealed,
  color,
}) => (
  <Svg width={15} height={15} viewBox="0 0 24 24" fill="none">
    {revealed ? (
      <>
        <Path
          d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"
          stroke={color}
          strokeWidth={1.8}
        />
        <Circle cx="12" cy="12" r="3" stroke={color} strokeWidth={1.8} />
      </>
    ) : (
      <>
        <Path
          d="M10.7 5.1A10.6 10.6 0 0 1 12 5c6.5 0 10 7 10 7a18 18 0 0 1-4.3 5.1M6.6 6.6A17.7 17.7 0 0 0 2 12s3.5 7 10 7a10 10 0 0 0 4.6-1.1"
          stroke={color}
          strokeWidth={1.8}
          strokeLinecap="round"
        />
        <Path
          d="M3 3l18 18"
          stroke={color}
          strokeWidth={1.8}
          strokeLinecap="round"
        />
      </>
    )}
  </Svg>
);

/**
 * Reusable per-user PQ Vault secret editor with masked `••••••••` (`secureTextEntry={true}`
 * by default), eye reveal toggles, + Add secret, Save/Delete, and Cloud VM sync.
 */
export const VaultSecretsEditor: React.FC<VaultSecretsEditorProps> = ({
  secrets,
  syncing = false,
  syncLabel = "Sync to Eigna Cloud",
  onSaveSecret,
  onDeleteSecret,
  onSyncSecrets,
}) => {
  const { theme } = useTheme();
  const [adding, setAdding] = useState(false);
  const [draftKey, setDraftKey] = useState("");
  const [draftValue, setDraftValue] = useState("");
  const [draftRevealed, setDraftRevealed] = useState(false);
  const [revealedKeys, setRevealedKeys] = useState<Record<string, boolean>>({});
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const entries = Object.entries(secrets).sort(([a], [b]) => a.localeCompare(b));

  const toggleReveal = (key: string) => {
    setRevealedKeys((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const handleSave = async () => {
    const keyRes = validateVaultSecretKey(draftKey);
    if (!keyRes.ok) {
      setError(keyRes.error);
      return;
    }
    const valRes = validateVaultSecretValue(draftValue);
    if (!valRes.ok) {
      setError(valRes.error);
      return;
    }
    setError(null);
    setSaving(true);
    try {
      await onSaveSecret(keyRes.key, valRes.value);
      setDraftKey("");
      setDraftValue("");
      setDraftRevealed(false);
      setAdding(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not save secret.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <View style={styles.root}>
      <View style={styles.topActions}>
        <Pressable
          accessibilityRole="button"
          onPress={() => {
            setAdding((prev) => !prev);
            setError(null);
          }}
          style={[styles.primaryPill, { backgroundColor: theme.accent }]}
        >
          <Text style={[styles.primaryPillText, { color: theme.accentInk }]}>
            {adding ? "Cancel" : "+ Add secret"}
          </Text>
        </Pressable>
        {onSyncSecrets ? (
          <Pressable
            accessibilityRole="button"
            disabled={syncing}
            onPress={() => {
              void onSyncSecrets();
            }}
            style={[
              styles.secondaryPill,
              {
                backgroundColor: theme.surface2,
                borderColor: theme.lineStrong,
                opacity: syncing ? 0.65 : 1,
              },
            ]}
          >
            {syncing ? (
              <View style={styles.loadingRow}>
                <ActivityIndicator size="small" color={theme.ink} />
                <Text style={[styles.secondaryPillText, { color: theme.ink }]}>
                  Syncing...
                </Text>
              </View>
            ) : (
              <Text style={[styles.secondaryPillText, { color: theme.ink }]}>
                {syncLabel}
              </Text>
            )}
          </Pressable>
        ) : null}
      </View>

      {adding ? (
        <View
          style={[
            styles.formBox,
            { backgroundColor: theme.surface2, borderColor: theme.lineStrong },
          ]}
        >
          <Text style={[styles.fieldLabel, { color: theme.soft }]}>
            Key (UPPER_SNAKE_CASE)
          </Text>
          <TextInput
            value={draftKey}
            onChangeText={(txt) => {
              setDraftKey(txt);
              setError(null);
            }}
            placeholder="STRIPE_API_KEY"
            placeholderTextColor={theme.muted}
            autoCapitalize="characters"
            autoCorrect={false}
            style={[
              styles.input,
              {
                backgroundColor: theme.canvas,
                borderColor: theme.line,
                color: theme.ink,
              },
            ]}
          />
          <Text style={[styles.fieldLabel, { color: theme.soft }]}>Value</Text>
          <View style={styles.secretInputRow}>
            <TextInput
              value={draftValue}
              onChangeText={(txt) => {
                setDraftValue(txt);
                setError(null);
              }}
              placeholder="••••••••"
              placeholderTextColor={theme.muted}
              secureTextEntry={!draftRevealed}
              autoCapitalize="none"
              autoCorrect={false}
              style={[
                styles.input,
                styles.secretInputFlex,
                {
                  backgroundColor: theme.canvas,
                  borderColor: theme.line,
                  color: theme.ink,
                },
              ]}
            />
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={
                draftRevealed ? "Hide secret value" : "Reveal secret value"
              }
              onPress={() => setDraftRevealed((prev) => !prev)}
              style={[
                styles.eyeBtn,
                { backgroundColor: theme.surface, borderColor: theme.line },
              ]}
            >
              <EyeIcon revealed={draftRevealed} color={theme.soft} />
            </Pressable>
          </View>
          <View style={styles.formActions}>
            <Pressable
              accessibilityRole="button"
              disabled={saving}
              onPress={() => {
                void handleSave();
              }}
              style={[styles.primaryPill, { backgroundColor: theme.accent }]}
            >
              <Text style={[styles.primaryPillText, { color: theme.accentInk }]}>
                {saving ? "Saving..." : "Save"}
              </Text>
            </Pressable>
          </View>
        </View>
      ) : null}

      {error ? (
        <View style={[styles.errorBox, { backgroundColor: theme.dangerBg }]}>
          <Text style={[styles.errorText, { color: theme.dangerInk }]}>
            {error}
          </Text>
        </View>
      ) : null}

      {entries.length === 0 ? (
        <Text style={[styles.emptyText, { color: theme.muted }]}>
          No vault secrets saved yet. Secrets stay masked and encrypted in
          secure storage and inject into active Cloud microVMs as environment
          variables.
        </Text>
      ) : (
        <View style={styles.list}>
          {entries.map(([key, value]) => {
            const revealed = Boolean(revealedKeys[key]);
            return (
              <View
                key={key}
                style={[
                  styles.secretRow,
                  { backgroundColor: theme.canvas, borderColor: theme.line },
                ]}
              >
                <View style={styles.secretRowCopy}>
                  <Text style={[styles.secretKeyText, { color: theme.ink }]}>
                    {key}
                  </Text>
                  <TextInput
                    value={revealed ? value : "••••••••••••"}
                    editable={false}
                    secureTextEntry={!revealed}
                    style={[styles.secretValReadonly, { color: theme.soft }]}
                  />
                </View>
                <View style={styles.secretRowBtns}>
                  <Pressable
                    accessibilityRole="button"
                    accessibilityLabel={
                      revealed ? `Hide ${key}` : `Reveal ${key}`
                    }
                    onPress={() => toggleReveal(key)}
                    style={[
                      styles.iconActionBtn,
                      { backgroundColor: theme.surface2, borderColor: theme.line },
                    ]}
                  >
                    <EyeIcon revealed={revealed} color={theme.soft} />
                  </Pressable>
                  <Pressable
                    accessibilityRole="button"
                    onPress={() => {
                      void onDeleteSecret(key);
                    }}
                    style={[
                      styles.deleteBtn,
                      { backgroundColor: theme.dangerBg },
                    ]}
                  >
                    <Text
                      style={[styles.deleteBtnText, { color: theme.dangerInk }]}
                    >
                      Delete
                    </Text>
                  </Pressable>
                </View>
              </View>
            );
          })}
        </View>
      )}
    </View>
  );
};

const styles = StyleSheet.create({
  root: {
    gap: 10,
  },
  topActions: {
    flexDirection: "row",
    flexWrap: "wrap",
    alignItems: "center",
    gap: 8,
  },
  primaryPill: {
    paddingHorizontal: 13,
    paddingVertical: 7,
    borderRadius: 999,
  },
  primaryPillText: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  secondaryPill: {
    paddingHorizontal: 12,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
  },
  secondaryPillText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  loadingRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  formBox: {
    borderRadius: RADII.md,
    borderWidth: 1,
    padding: 12,
    gap: 8,
  },
  fieldLabel: {
    fontFamily: FONTS.medium,
    fontSize: 11.5,
  },
  input: {
    height: 38,
    borderRadius: 9,
    borderWidth: 1,
    paddingHorizontal: 10,
    fontFamily: FONTS.regular,
    fontSize: 13,
  },
  secretInputRow: {
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  secretInputFlex: {
    flex: 1,
    minWidth: 0,
  },
  eyeBtn: {
    width: 38,
    height: 38,
    borderRadius: 9,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  formActions: {
    flexDirection: "row",
    justifyContent: "flex-end",
  },
  errorBox: {
    borderRadius: RADII.sm,
    paddingHorizontal: 10,
    paddingVertical: 8,
  },
  errorText: {
    fontFamily: FONTS.medium,
    fontSize: 12,
  },
  emptyText: {
    fontFamily: FONTS.regular,
    fontSize: 12.5,
    lineHeight: 18,
  },
  list: {
    gap: 8,
  },
  secretRow: {
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "space-between",
    gap: 8,
    paddingHorizontal: 11,
    paddingVertical: 9,
    borderRadius: RADII.md,
    borderWidth: 1,
  },
  secretRowCopy: {
    flex: 1,
    minWidth: 0,
    gap: 2,
  },
  secretKeyText: {
    fontFamily: FONTS.semibold,
    fontSize: 12,
  },
  secretValReadonly: {
    fontFamily: FONTS.regular,
    fontSize: 12,
    padding: 0,
    margin: 0,
  },
  secretRowBtns: {
    flexDirection: "row",
    alignItems: "center",
    gap: 6,
  },
  iconActionBtn: {
    width: 32,
    height: 30,
    borderRadius: 8,
    borderWidth: 1,
    alignItems: "center",
    justifyContent: "center",
  },
  deleteBtn: {
    paddingHorizontal: 10,
    paddingVertical: 6,
    borderRadius: 8,
  },
  deleteBtnText: {
    fontFamily: FONTS.semibold,
    fontSize: 11.5,
  },
});
