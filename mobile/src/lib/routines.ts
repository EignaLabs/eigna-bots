export interface RoutineDraft {
  does: "act" | "tell";
  instruction: string;
  title: string;
  starts: "schedule" | "unsaid";
  cron: string | null;
  timezone: string;
}

export type RoutineReading =
  | { kind: "ready"; draft: RoutineDraft }
  | { kind: "needs_more"; draft: RoutineDraft; missing: string }
  | { kind: "refused"; detail: string; fix: string }
  | { kind: "not_routine" };

export interface RoutineSummary {
  id: string;
  coworkerId: string;
  coworkerName: string;
  groupId?: string | null;
  title: string;
  instruction: string;
  schedule: string;
  cron?: string | null;
  timezone: string;
  enabled: boolean;
  nextRunAt: string;
  lastRunAt?: string | null;
  lastRunStatus?: string | null;
  lastRunEpochSecs?: number | null;
  lastSummary?: string | null;
}

export const ROUTINE_CADENCE_PRESETS: ReadonlyArray<{
  label: string;
  prefix: string;
  defaultSentence: string;
}> = [
  {
    label: "Every 30m",
    prefix: "Every 30 minutes",
    defaultSentence: "Every 30 minutes check Gmail and draft replies",
  },
  {
    label: "Hourly",
    prefix: "Every hour",
    defaultSentence: "Every hour summarize open updates and blockers",
  },
  {
    label: "Daily 9:00",
    prefix: "Daily at 9:00",
    defaultSentence: "Daily at 9:00 prepare a morning status brief",
  },
  {
    label: "Weekdays 8:30",
    prefix: "Weekdays at 8:30",
    defaultSentence: "Weekdays at 8:30 review priorities and open items",
  },
];

export const ROUTINE_PRESETS: ReadonlyArray<{ label: string; sentence: string }> = [
  {
    label: "Every 30m",
    sentence: "Every 30 minutes check Gmail and draft replies",
  },
  {
    label: "Weekday brief",
    sentence: "Every weekday at 9am summarize priorities and open items",
  },
  {
    label: "Invoice check",
    sentence: "Tell me when invoices fail",
  },
  {
    label: "Every 5 min",
    sentence: "Every 5 minutes check workspace status",
  },
];

export function applyRoutineCadencePreset(
  currentInput: string,
  prefix: string,
  defaultSentence: string
): string {
  const trimmed = currentInput.trim();
  if (!trimmed) return defaultSentence;
  const lower = trimmed.toLowerCase();
  const knownPrefixes = [
    "every 30 minutes ",
    "every 30m ",
    "every 15 minutes ",
    "every 15m ",
    "every hour ",
    "hourly ",
    "daily at 9:00 ",
    "daily 9:00 ",
    "daily ",
    "weekdays at 8:30 ",
    "weekdays 8:30 ",
    "every weekday at 9am ",
    "weekdays at 9:00 ",
  ];
  for (const known of knownPrefixes) {
    if (lower.startsWith(known)) {
      const rest = trimmed.slice(known.length).trim();
      return rest ? `${prefix} ${rest}` : defaultSentence;
    }
  }
  return `${prefix} ${trimmed}`;
}

export function formatScheduleLabel(cron: string): string {
  switch (cron.trim()) {
    case "*/15 * * * *":
      return "Every 15m (*/15 * * * *)";
    case "*/30 * * * *":
      return "Every 30m (*/30 * * * *)";
    case "0 * * * *":
      return "Hourly (0 * * * *)";
    case "0 9 * * *":
      return "Daily 9:00 (0 9 * * *)";
    case "30 8 * * 1-5":
      return "Weekdays 8:30 (30 8 * * 1-5)";
    case "0 9 * * 1-5":
      return "Weekdays 9:00 (0 9 * * 1-5)";
    default:
      return `Scheduled (${cron.trim()})`;
  }
}

export function routinesForBot(
  routines: readonly RoutineSummary[],
  botId: string
): RoutineSummary[] {
  return routines.filter(
    (r) => !(r.groupId && r.groupId.trim().length > 0) && r.coworkerId === botId
  );
}

export function routinesForGroup(
  routines: readonly RoutineSummary[],
  groupId: string
): RoutineSummary[] {
  return routines.filter((r) => r.groupId?.trim() === groupId);
}

/**
 * Migrates any legacy unscoped routine (lacking both `coworkerId` and `groupId`)
 * onto `cw-general` (Orchestrator Bot) so zero routines are lost.
 */
export function migrateLegacyRoutines(
  routines: readonly RoutineSummary[]
): RoutineSummary[] {
  return routines.map((r) => {
    const hasGroup = Boolean(r.groupId && r.groupId.trim().length > 0);
    const hasBot = Boolean(r.coworkerId && r.coworkerId.trim().length > 0);
    if (!hasGroup && !hasBot) {
      return {
        ...r,
        coworkerId: "cw-general",
        coworkerName: r.coworkerName || "Orchestrator Bot",
      };
    }
    return r;
  });
}

export function readRoutineSentence(sentence: string): RoutineReading {
  const trimmed = sentence.trim();
  if (!trimmed) {
    return { kind: "not_routine" };
  }
  const lower = trimmed.toLowerCase();

  if (
    lower.includes("every 1 minute") ||
    lower.includes("every 5 minutes") ||
    lower.includes("every 5m") ||
    lower.includes("every minute") ||
    lower.includes("every second")
  ) {
    return {
      kind: "refused",
      detail: "Routines may run at most every 15 minutes.",
      fix: 'Try "Every 15 minutes" or "Every hour" instead.',
    };
  }

  const hasSchedule =
    lower.includes("weekday") ||
    lower.includes("every day") ||
    lower.includes("daily") ||
    lower.includes("weekly") ||
    lower.includes("friday") ||
    lower.includes("monday") ||
    lower.includes("morning") ||
    lower.includes("at 9") ||
    lower.includes("at 8") ||
    lower.includes("8:30") ||
    lower.includes("9:00") ||
    lower.includes("every hour") ||
    lower.includes("hourly") ||
    lower.includes("every 15") ||
    lower.includes("every 30");

  if (hasSchedule) {
    let cron = "0 9 * * *";
    if (lower.includes("weekday") && lower.includes("8:30")) cron = "30 8 * * 1-5";
    else if (lower.includes("weekday")) cron = "0 9 * * 1-5";
    else if (lower.includes("friday")) cron = "0 16 * * 5";
    else if (lower.includes("monday")) cron = "0 9 * * 1";
    else if (lower.includes("every 15")) cron = "*/15 * * * *";
    else if (lower.includes("every 30")) cron = "*/30 * * * *";
    else if (lower.includes("hour")) cron = "0 * * * *";

    return {
      kind: "ready",
      draft: {
        does: "act",
        instruction: trimmed,
        title: trimmed.slice(0, 52),
        starts: "schedule",
        cron,
        timezone: "Local",
      },
    };
  }

  if (
    lower.includes("tell me") ||
    lower.includes("when ") ||
    lower.includes("summarize") ||
    lower.includes("remind")
  ) {
    return {
      kind: "needs_more",
      draft: {
        does: "tell",
        instruction: trimmed,
        title: trimmed.slice(0, 52),
        starts: "unsaid",
        cron: null,
        timezone: "Local",
      },
      missing: 'schedule or time (for example: "every weekday at 9am")',
    };
  }

  return { kind: "not_routine" };
}
