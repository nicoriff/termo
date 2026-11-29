import { describe, expect, it } from "vitest";
import { isInside, parseCopyList, taskSlug, worktreeFor } from "./worktree-model";

describe("taskSlug", () => {
  it("turns a task's name into part of a branch", () => {
    expect(taskSlug("Login con OAuth")).toBe("login-con-oauth");
    expect(taskSlug("  Arreglar el menú de Preferencias!! ")).toBe("arreglar-el-menu-de-preferencias");
    expect(taskSlug("fix #123: crash")).toBe("fix-123-crash");
    expect(taskSlug("año / niño")).toBe("ano-nino");
  });

  it("is empty when nothing usable is left", () => {
    expect(taskSlug("")).toBe("");
    expect(taskSlug("¿?¡!")).toBe("");
    expect(taskSlug("日本語")).toBe("");
  });

  it("stays short and never ends in a dash", () => {
    const slug = taskSlug("a".repeat(39) + " bbbbbbb");
    expect(slug.length).toBeLessThanOrEqual(40);
    expect(slug.endsWith("-")).toBe(false);
  });
});

describe("worktreeFor", () => {
  const known = [{ path: "E:\\Proyectos\\Termo.worktrees\\login" }, { path: "/home/me/app.worktrees/x" }];

  it("finds the worktree a folder is in, whatever the separators and case on Windows", () => {
    expect(worktreeFor("e:/proyectos/termo.worktrees/login/src", known)).toBe(known[0]);
    expect(worktreeFor("E:\\Proyectos\\Termo.worktrees\\login", known)).toBe(known[0]);
    expect(worktreeFor("/home/me/app.worktrees/x/", known)).toBe(known[1]);
  });

  it("doesn't take a sibling with a longer name for it", () => {
    expect(worktreeFor("E:\\Proyectos\\Termo.worktrees\\login-2", known)).toBeUndefined();
    expect(worktreeFor("/home/me/app.worktrees/X", known)).toBeUndefined();
    expect(worktreeFor(undefined, known)).toBeUndefined();
    expect(isInside("/a/b", "/a/b")).toBe(true);
  });
});

describe("parseCopyList", () => {
  it("takes one per line or comma", () => {
    expect(parseCopyList(".env, .env.local\n\n .claude/settings.local.json ")).toEqual([
      ".env",
      ".env.local",
      ".claude/settings.local.json",
    ]);
    expect(parseCopyList("  ")).toEqual([]);
  });
});
