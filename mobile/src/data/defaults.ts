import type { AvatarId } from "./avatars";
import type { EignaAccount, ModelItem } from "../lib/gatewayApi";
import type { ApprovalItem, ChatMessage, ConversationSummary, CoWorker, HarnessItem, PluginApp, SharedVmState } from "../lib/appState";

export const DEFAULT_COWORKERS: readonly CoWorker[] = [
  {
    id: "cw-general",
    name: "General Assistant",
    role: "Everyday work",
    summary: "Writing, planning, and daily tasks.",
    outfitId: "b01" as AvatarId,
    systemPrompt: "You are General Assistant, a clear, concise, practical Bot.",
    modelChoice: { kind: "eigna", modelId: "eigna-base" },
    reasoningEffort: "medium",
    runtimeMode: "local_free",
    cloudVmState: "local_only",
  },
  {
    id: "cw-coding",
    name: "Coding Bot",
    role: "Engineering",
    summary: "Writes, reviews, and fixes code.",
    outfitId: "b02" as AvatarId,
    systemPrompt: "You are Coding Bot, a senior engineer. Keep answers direct and actionable.",
    modelChoice: { kind: "eigna", modelId: "eigna-base" },
    reasoningEffort: "medium",
    runtimeMode: "local_free",
    cloudVmState: "local_only",
  },
  {
    id: "cw-research",
    name: "Research Scout",
    role: "Research",
    summary: "Compares options and sources.",
    outfitId: "b06" as AvatarId,
    systemPrompt: "You are Research Scout, a clear analyst who structures findings and notes uncertainty.",
    modelChoice: { kind: "eigna", modelId: "eigna-base" },
    reasoningEffort: "medium",
    runtimeMode: "local_free",
    cloudVmState: "local_only",
  },
  {
    id: "cw-markets",
    name: "Markets Specialist",
    role: "Markets & risk",
    summary: "Forecasts, risk, and trade drafts.",
    outfitId: "b03" as AvatarId,
    systemPrompt: "You are Markets Specialist. Report forecasts and risk clearly, and pause trade proposals for inline approval.",
    modelChoice: { kind: "markets_mcp" },
    reasoningEffort: "medium",
    runtimeMode: "local_free",
    cloudVmState: "local_only",
  },
];

export const PLUGIN_PAGE_1: readonly PluginApp[] = [
  {
    slug: "github",
    name: "GitHub",
    description: "Repositories, issues and pull requests",
    category: "developer",
    enabled: false,
  },
  {
    slug: "slack",
    name: "Slack",
    description: "Team channels, digests and status updates",
    category: "communication",
    enabled: false,
  },
  {
    slug: "linear",
    name: "Linear",
    description: "Issue tracking, sprints and roadmap cycles",
    category: "productivity",
    enabled: false,
  },
  {
    slug: "notion",
    name: "Notion",
    description: "Company wiki, specs and meeting notes",
    category: "productivity",
    enabled: false,
  },
  {
    slug: "google-drive",
    name: "Google Drive",
    description: "Shared company documents, policies and decks",
    category: "productivity",
    enabled: false,
  },
  {
    slug: "gmail",
    name: "Gmail",
    description: "Inbox triage, thread summaries and drafts",
    category: "communication",
    enabled: false,
  },
];

export const PLUGIN_PAGE_2: readonly PluginApp[] = [
  {
    slug: "jira",
    name: "Jira",
    description: "Engineering tickets, boards and releases",
    category: "developer",
    enabled: false,
  },
  {
    slug: "hubspot",
    name: "HubSpot",
    description: "CRM accounts, contacts and deal pipeline",
    category: "finance",
    enabled: false,
  },
  {
    slug: "stripe",
    name: "Stripe",
    description: "Invoices, refunds and subscription billing",
    category: "finance",
    enabled: false,
  },
  {
    slug: "figma",
    name: "Figma",
    description: "Design frames, tokens and comments",
    category: "productivity",
    enabled: false,
  },
  {
    slug: "discord",
    name: "Discord",
    description: "Community channels, alerts and threads",
    category: "communication",
    enabled: false,
  },
  {
    slug: "postgres",
    name: "Postgres",
    description: "Read-only schema inspection and SQL queries",
    category: "developer",
    enabled: false,
  },
];

export const DEFAULT_HARNESSES: readonly HarnessItem[] = [
  {
    id: "h-eigna-gateway",
    name: "Eigna Gateway",
    detail: "api.eigna.ai · eigna/1",
    endpoint: "https://api.eigna.ai",
    status: "connected",
    kind: "eigna",
  },
  {
    id: "h-markets-mcp",
    name: "Markets MCP",
    detail: "eigna://plugin/markets · Local & remote",
    endpoint: "http://127.0.0.1:8765/mcp",
    status: "ready",
    kind: "mcp",
  },
  {
    id: "h-desktop-relay",
    name: "Desktop Companion",
    detail: "eigna://vm/shared · Encrypted relay",
    endpoint: "eigna://vm/shared",
    status: "ready",
    kind: "relay",
  },
  {
    id: "h-custom-endpoint",
    name: "Private Endpoint",
    detail: "Self-hosted inference URL",
    endpoint: "https://models.internal.example/v1",
    status: "available",
    kind: "custom",
  },
];

export const INITIAL_SHARED_VM: SharedVmState = {
  uri: "eigna://vm/shared",
  powerState: "stopped",
  backend: "Shared Linux Container",
  containerName: "eigna-shared-vm",
  containerId: "Standby",
  uptime: "Standby",
  detail: "One warm Linux container shared across all Bots with isolated folders.",
  lastCheckOutput: null,
  events: ["Shared VM ready to wake."],
};

/**
 * Visual-QA fixture data used ONLY when local web preview opens `?fixture=<scene>`.
 * Never activated on production builds or native devices.
 */
export interface VisualQaFixture {
  account: EignaAccount;
  models: ModelItem[];
  conversations: ConversationSummary[];
  messagesByConversation: Record<string, ChatMessage[]>;
  approvals: ApprovalItem[];
  plugins: PluginApp[];
  sharedVm: SharedVmState;
}

export function buildVisualQaFixture(): VisualQaFixture {
  const account: EignaAccount = {
    userId: "usr-qa-1",
    email: "alex@eigna.ai",
    name: "Alex",
    role: "admin",
    orgId: "org-eigna",
    orgSlug: "eigna-labs",
    orgName: "Eigna Labs",
    companyId: "comp-eigna-labs",
    approved: true,
    memberships: [
      {
        orgId: "org-eigna",
        orgSlug: "eigna-labs",
        orgDisplayName: "Eigna Labs",
        orgSector: "software",
        role: "admin",
      },
      {
        orgId: "org-atlas",
        orgSlug: "atlas-capital",
        orgDisplayName: "Atlas Capital",
        orgSector: "finance",
        role: "member",
      },
    ],
  };

  const models: ModelItem[] = [
    {
      id: "eigna-base",
      name: "Eigna Base",
      kind: "base",
      status: "ready",
      version: "v1",
      tier: "base",
      business: "general",
      variant: "shared-base",
      packKind: null,
      readiness: "ready",
      missing: [],
      servingState: "ready",
      protocolUri: "eigna://base/eigna-base",
      autoLearningUnits: 0,
      autoLearningTarget: 100,
    },
    {
      id: "mod-coding-v1",
      name: "Eigna Labs AI · Coding",
      kind: "coding",
      status: "ready",
      version: "v1",
      tier: "company",
      business: "coding",
      variant: null,
      packKind: null,
      readiness: "ready",
      missing: [],
      servingState: "ready",
      protocolUri: "eigna://org/eigna-labs/model/mod-coding-v1",
      autoLearningUnits: 64,
      autoLearningTarget: 100,
    },
    {
      id: "mod-finance-custom",
      name: "Treasury Risk Pack",
      kind: "finance",
      status: "warming",
      version: "v2",
      tier: "custom",
      business: "finance",
      variant: null,
      packKind: "custom",
      readiness: "warming",
      missing: ["serving_warming"],
      servingState: "warming",
      protocolUri: "eigna://org/eigna-labs/model/mod-finance-custom",
      autoLearningUnits: 28,
      autoLearningTarget: 100,
    },
  ];

  const conversations: ConversationSummary[] = [
    {
      id: "conv-markets",
      title: "BTC volatility risk check",
      coworkerId: "cw-markets",
      preview: "Pause before submitting draft order",
      updatedAt: "Now",
      hasUnread: false,
    },
    {
      id: "conv-coding",
      title: "Fix mobile auth handoff",
      coworkerId: "cw-coding",
      preview: "PKCE exchange tests are green.",
      updatedAt: "2m",
      hasUnread: true,
    },
    {
      id: "conv-general",
      title: "Monday leadership notes",
      coworkerId: "cw-general",
      preview: "Drafted three bullets for the review.",
      updatedAt: "18m",
      hasUnread: false,
    },
  ];

  const messagesByConversation: Record<string, ChatMessage[]> = {
    "conv-markets": [
      {
        id: "m-1",
        role: "user",
        content: "Check BTC 24h volatility regime and prepare a $2,500 hedge draft.",
        timestamp: "10:14",
      },
      {
        id: "m-2",
        role: "assistant",
        content:
          "Realized 24h volatility is 41% annualized (elevated regime). I prepared a conservative hedge draft capped at 1.2% portfolio risk. Review and approve below before anything is sent.",
        timestamp: "10:14",
        engineLabel: "Eigna Base",
        routingReceipt: "Private · Markets",
      },
    ],
    "conv-coding": [
      {
        id: "m-3",
        role: "user",
        content: "Verify PKCE S256 handoff polling and URI validation.",
        timestamp: "10:12",
      },
      {
        id: "m-4",
        role: "assistant",
        content:
          "Verified S256 challenge generation, 2-second polling loop, and anti-traversal checks across all seven eigna:// resource kinds.",
        timestamp: "10:12",
        engineLabel: "Eigna Labs AI · Coding",
        routingReceipt: "Private · Local",
        reasoningContent:
          "Checked PKCE S256 challenge vector against RFC 7636, confirmed 2s polling stops on approval or 403 refusal, and verified path segment sanitization rejects dot-dot traversal.",
      },
    ],
    "conv-general": [],
  };

  const approvals: ApprovalItem[] = [
    {
      id: "apr-1",
      coworkerId: "cw-markets",
      conversationId: "conv-markets",
      title: "Submit BTC hedge draft",
      detail: "Size: $2,500 · Max slippage 0.15% · Paper venue first",
      status: "pending",
    },
  ];

  const plugins: PluginApp[] = [
    ...PLUGIN_PAGE_1.map((p) =>
      p.slug === "github" || p.slug === "linear" ? { ...p, enabled: true } : { ...p }
    ),
    ...PLUGIN_PAGE_2.map((p) => ({ ...p })),
  ];

  const sharedVm: SharedVmState = {
    ...INITIAL_SHARED_VM,
    powerState: "running",
    containerId: "vm-94f2a81c",
    uptime: "Up 42m",
    detail: "Warm Linux container active across all Bots with isolated workspace folders.",
    events: [
      "Coding Bot mounted /workspace/cw-coding",
      "Shared VM woken via eigna://vm/shared",
    ],
  };

  return {
    account,
    models,
    conversations,
    messagesByConversation,
    approvals,
    plugins,
    sharedVm,
  };
}
