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
  title: string;
  instruction: string;
  schedule: string;
  timezone: string;
  enabled: boolean;
  nextRunAt: string;
}

export const ROUTINE_PRESETS: ReadonlyArray<{ label: string; sentence: string }> = [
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

export function readRoutineSentence(sentence: string): RoutineReading {
  const trimmed = sentence.trim();
  if (!trimmed) {
    return { kind: "not_routine" };
  }
  const lower = trimmed.toLowerCase();

  if (
    lower.includes("every 1 minute") ||
    lower.includes("every 5 minutes") ||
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
    lower.includes("every hour") ||
    lower.includes("every 15") ||
    lower.includes("every 30");

  if (hasSchedule) {
    let cron = "0 9 * * *";
    if (lower.includes("weekday")) cron = "0 9 * * 1-5";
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
