/**
 * Compact `/` slash-command palette catalog for Composer matching desktop Bot skills/commands.
 */

export type SlashCommandAction =
  | "insert_prompt"
  | "toggle_voice"
  | "open_vm"
  | "new_bot"
  | "new_chat"
  | "edit_bot";

export interface SlashCommandItem {
  id: string;
  trigger: string;
  title: string;
  description: string;
  scopeLabel: "Bot" | "Built-in";
  action: SlashCommandAction;
  promptTemplate?: string;
}

export function buildSlashCommands(options?: {
  botName?: string;
  inheritHostSkills?: boolean;
  hasCloudVm?: boolean;
}): SlashCommandItem[] {
  const botLabel = options?.botName?.trim() || "Bot";
  const list: SlashCommandItem[] = [
    {
      id: "cmd-voice",
      trigger: "/voice",
      title: "Toggle Duplex Voice",
      description: `Start or stop live Duplex Voice with ${botLabel}`,
      scopeLabel: "Bot",
      action: "toggle_voice",
    },
    ...(options?.hasCloudVm
      ? [
          {
            id: "cmd-vm",
            trigger: "/vm",
            title: "Open Eigna Cloud",
            description: "Inspect Screen, Terminal, Files, and Vault",
            scopeLabel: "Bot" as const,
            action: "open_vm" as const,
          },
        ]
      : []),
    {
      id: "cmd-edit",
      trigger: "/edit",
      title: "Edit Bot",
      description: `Customize ${botLabel} look, voice, and skills`,
      scopeLabel: "Bot",
      action: "edit_bot",
    },
    {
      id: "cmd-new-chat",
      trigger: "/clear",
      title: "New chat",
      description: `Start a fresh conversation with ${botLabel}`,
      scopeLabel: "Built-in",
      action: "new_chat",
    },
    {
      id: "cmd-new-bot",
      trigger: "/new-bot",
      title: "Create Bot",
      description: "Open New Bot studio to build a specialist",
      scopeLabel: "Built-in",
      action: "new_bot",
    },
    {
      id: "cmd-summarize",
      trigger: "/summarize",
      title: "Summarize",
      description: "Summarize the key points in concise bullets",
      scopeLabel: "Built-in",
      action: "insert_prompt",
      promptTemplate: "Summarize the key points concisely: ",
    },
    {
      id: "cmd-review",
      trigger: "/review",
      title: "Review",
      description: "Audit for bugs, regressions, and edge cases",
      scopeLabel: options?.inheritHostSkills === false ? "Built-in" : "Bot",
      action: "insert_prompt",
      promptTemplate: "Review the following for bugs and edge cases: ",
    },
    {
      id: "cmd-plan",
      trigger: "/plan",
      title: "Plan",
      description: "Draft a clear step-by-step execution plan",
      scopeLabel: options?.inheritHostSkills === false ? "Built-in" : "Bot",
      action: "insert_prompt",
      promptTemplate: "Create a concise step-by-step plan for: ",
    },
    {
      id: "cmd-help",
      trigger: "/help",
      title: "Help",
      description: "List what this Bot and its plugins can do",
      scopeLabel: "Built-in",
      action: "insert_prompt",
      promptTemplate: "What tasks, skills, and plugins can you help me with right now?",
    },
  ];
  return list;
}

/**
 * Returns matching slash commands when `draft` begins with `/` (before any newline).
 */
export function filterSlashCommands(
  draft: string,
  commands: readonly SlashCommandItem[]
): SlashCommandItem[] {
  if (!draft.startsWith("/")) return [];
  if (draft.includes("\n")) return [];
  const spaceIdx = draft.indexOf(" ");
  if (spaceIdx !== -1) return [];
  const prefix = draft.trim().toLowerCase();
  return commands
    .filter(
      (cmd) =>
        cmd.trigger.toLowerCase().startsWith(prefix) ||
        cmd.title.toLowerCase().includes(prefix.slice(1))
    )
    .slice(0, 6);
}
