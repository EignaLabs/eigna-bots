import { describe, expect, it } from "vitest";
import { parseMarkdownMessageBlocks } from "../src/lib/markdownTables";
import { buildSlashCommands, filterSlashCommands } from "../src/lib/slashCommands";

describe("Markdown table parser & Composer slash commands", () => {
  it("parses GFM pipe tables with column alignments and interleaved text cleanly", () => {
    const md = [
      "Quarterly summary:",
      "",
      "| Metric | Q3 | Q4 |",
      "| :--- | :---: | ---: |",
      "| Revenue | $1.2M | $1.8M |",
      "| Margin | 64% | 71% |",
      "",
      "Ready to proceed.",
    ].join("\n");

    const blocks = parseMarkdownMessageBlocks(md);
    expect(blocks).toEqual([
      { type: "text", text: "Quarterly summary:\n" },
      {
        type: "table",
        headers: ["Metric", "Q3", "Q4"],
        alignments: ["left", "center", "right"],
        rows: [
          ["Revenue", "$1.2M", "$1.8M"],
          ["Margin", "64%", "71%"],
        ],
      },
      { type: "text", text: "\nReady to proceed." },
    ]);
  });

  it("handles escaped pipes inside cells and ignores pipe tables inside fenced code blocks", () => {
    const md = [
      "```markdown",
      "| Raw | Code |",
      "| --- | --- |",
      "| a | b |",
      "```",
      "",
      "| Pattern | Match |",
      "| --- | --- |",
      "| foo\\|bar | yes |",
    ].join("\n");

    const blocks = parseMarkdownMessageBlocks(md);
    expect(blocks).toHaveLength(2);
    expect(blocks[0].type).toBe("text");
    expect(blocks[0].type === "text" && blocks[0].text).toContain("| Raw | Code |");
    expect(blocks[1]).toEqual({
      type: "table",
      headers: ["Pattern", "Match"],
      alignments: ["left", "left"],
      rows: [["foo|bar", "yes"]],
    });
  });

  it("builds Bot & Built-in slash commands and filters on / prefix cleanly", () => {
    const cloudCmds = buildSlashCommands({
      botName: "Release Bot",
      inheritHostSkills: true,
      hasCloudVm: true,
    });
    expect(cloudCmds.some((c) => c.trigger === "/voice")).toBe(true);
    expect(cloudCmds.some((c) => c.trigger === "/vm" && c.title === "Open Eigna Cloud")).toBe(
      true
    );
    expect(cloudCmds.some((c) => c.trigger === "/edit")).toBe(true);

    const localCmds = buildSlashCommands({
      botName: "Local Bot",
      inheritHostSkills: false,
      hasCloudVm: false,
    });
    expect(localCmds.some((c) => c.trigger === "/vm")).toBe(false);
    expect(localCmds.find((c) => c.trigger === "/review")?.scopeLabel).toBe("Built-in");

    // Filtering triggers only on leading `/` without spaces or newlines.
    expect(filterSlashCommands("hello", cloudCmds)).toEqual([]);
    expect(filterSlashCommands("/voice now", cloudCmds)).toEqual([]);
    expect(filterSlashCommands("/", cloudCmds).length).toBeLessThanOrEqual(6);
    expect(filterSlashCommands("/voi", cloudCmds).map((c) => c.trigger)).toEqual(["/voice"]);
    expect(filterSlashCommands("/new-b", cloudCmds).map((c) => c.trigger)).toEqual(["/new-bot"]);
    expect(filterSlashCommands("/new", cloudCmds).map((c) => c.trigger)).toEqual([
      "/clear",
      "/new-bot",
    ]);
  });
});
