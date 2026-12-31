//! Translations for the user-visible strings produced by the backend (errors
//! shown in the UI, window titles). The frontend resolves the effective
//! language (including "system") and reports it via `set_ui_language`.
//!
//! Every `Msg` must be translated for every `Lang`: `tr_in` matches on both,
//! so a missing translation fails to compile.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Lang {
    Es = 0,
    En = 1,
}

static CURRENT: AtomicU8 = AtomicU8::new(Lang::Es as u8);

pub fn set(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == Lang::En as u8 {
        Lang::En
    } else {
        Lang::Es
    }
}

pub enum Msg<'a> {
    PreferencesTitle,
    HomeDirNotFound,
    NotAJsonObject(&'a str),
    HooksNotAnObject,
    HooksEventNotAList(&'a str),
    OhMyPoshNoBinary,
    StarshipNoBinary,
    StarshipNotInstalled,
    InvalidThemeName(&'a str),
    FontFileNotFound(&'a str),
    ClaudeCliNotFound,
    CodexCliNotFound,
    GeminiCliNotFound,
    CopilotCliNotFound,
    GrokCliNotFound,
    OpenCodeCliNotFound,
    AntigravityCliNotFound,
    /// the .jsonc file
    OpenCodeJsoncConfig(&'a str),
    /// the file
    HookFileNotOurs(&'a str),
    LocalOllamaError(&'a str),
    LocalOllamaUnreachable(&'a str),
    LocalBadModelName(&'a str),
    LocalPullCancelled,
    LocalPullIncomplete,
    LocalOllamaNotInstalled,
    LocalOllamaStartFailed(&'a str),
    LocalOllamaNoAnswer,
    LocalInstallBusy,
    LocalInstallLinux,
    LocalInstallCancelled,
    LocalInstallFailed(&'a str),
    LocalMoveBusy,
    LocalRemoteHost,
    LocalRemoteStop,
    /// needed, free
    LocalNotEnoughSpace(&'a str, &'a str),
    LocalMoveFailed(&'a str),
    LocalMoveLostModels(&'a str),
    LocalMoveCancelled,
    LocalMoveCorrupt(&'a str),
    LocalAgentsBusy,
    LocalModelNote,
    NpmNotFound,
    AgentInstallBusy,
    AgentInstallCancelled,
    AgentInstallBadFolder(&'a str),
    AgentInstallFailed(&'a str),
    AgentInstallNoPermission(&'a str),
    AgentInstalledNotFound(&'a str),
    MarketplaceCommandFailed(&'a str),
    InvalidComponentName(&'a str),
    CodexHasNoPlugins,
    McpRegistryUnreachable(&'a str),
    McpCodexHeadersUnsupported,
    /// the name, the agent
    McpNameTaken(&'a str, &'a str),
    SourceKeyMissing,
    SourceKeyInvalid,
    SourceNeedsNoKey,
    /// the error
    SourceKeyNotSaved(&'a str),
    SmitheryKeyRejected,
    SmitheryNotFound,
    SmitheryRateLimited,
    /// the error
    SmitheryUnreachable(&'a str),
    UnsafeMcpLaunchValue(&'a str),
    UnsafeMcpRemoteUrl(&'a str),
    /// (folder, OS error)
    FolderUnreadable(&'a str, &'a str),
    FolderNameInvalid(&'a str),
    FolderExists(&'a str),
    /// (folder name, OS error)
    FolderCreateFailed(&'a str, &'a str),
    /// (file name, OS error)
    FileReadFailed(&'a str, &'a str),
    /// (file name, limit in MB)
    FileTooLarge(&'a str, u64),
    FileNotText(&'a str),
    /// (file name, OS error)
    FileWriteFailed(&'a str, &'a str),
    AgentTaskMissing,
    AgentAlreadyRunning,
    AgentWorkDirMissing(&'a str),
    AgentRunFailed(&'a str),
    AgentSaveFailed(&'a str),
    AgentStopped,
    /// minutes
    AgentTimedOut(u32),
    /// agent's name: notifications from the agents' own process (see
    /// agents/host/notify.rs), as the app's windows word them.
    AgentNotifySuccess(&'a str),
    AgentNotifyFailed(&'a str),
    AgentNotifyQuestion(&'a str),
    /// agent, orchestration
    OrchestrationNotifyQuestion(&'a str, &'a str),
    OrchestrationNotifyDone(&'a str),
    OrchestrationNotifyAwaitingApproval(&'a str),
    OrchestrationNotifyPaused(&'a str),
    OrchestrationNotifyFailed(&'a str),
    /// The agents run in their own process, and it isn't answering.
    AgentsHostDown,
    /// Switching where the agents run while some run.
    AgentsHostBusy,
    AgentsHostStartFailed(&'a str),
    /// exit code
    AgentExitedWith(&'a str),
    AgentSecretFailed(&'a str),
    AgentDraftFailed(&'a str),
    AgentGithubNeedsRepo,
    AgentGithubClaudeOnly,
    AgentGithubWriteFailed(&'a str),
    AgentConnectorIncomplete,
    AgentConnectorBadName(&'a str),
    AgentImportNotAgent,
    AgentGitNotRepo(&'a str),
    AgentHookFailed(&'a str),
    AgentImportTooNew,
    /// (file, OS error)
    AgentFileFailed(&'a str, &'a str),
    /// the connector's name
    AgentBadConnectorName(&'a str),
    /// the variable's name
    AgentBadVariable(&'a str),
    /// the model
    AgentBadModel(&'a str),
    /// (agent, why)
    AgentImportRejected(&'a str, &'a str),
    /// The agent CLI is installed under a path cmd.exe can't be trusted to read as one.
    AgentLaunchUnsafePath(&'a str),
    /// A favorite for an unknown agent or with an id that can't be reopened.
    AgentFavoriteInvalid,
    /// automatic runs a day
    ProjectDailyLimit(u32),
    ProjectNotFound,
    ProjectNoEntry,
    TeamStepPlan,
    TeamStepWork,
    TeamStepSynthesize,
    TeamStepReview,
    TeamStepArgue,
    TeamStepJudge,
    TeamStepVote,
    TeamStepPropose,
    TeamStepTally,
    TeamStepSlice,
    TeamStepVerify,
    TeamSecurity,
    TeamFix,
    TeamLesson,
    TeamUnavailable,
    AgentReadFolder(&'a str),
    AgentFolderAllowed,
    AgentFolderDenied,
    TeamMessageInvalid,
    ProjectDraftFailed(&'a str),
    ProjectImproveFailed(&'a str),
    ProjectImportNotProject,
    ProjectVersionMissing,
    /// the system's error
    KeepAwakeFailed(&'a str),
    /// Why the computer is kept awake, as the system lists it (Linux).
    KeepAwakeReason,
    /// An agent run asked for while Modo IA is off (see ai_mode.rs).
    AiModeOff,
    AskFolderRunsPrograms,
    /// the planner's error
    OrchestrationPlanFailed(&'a str),
    /// the error
    OrchestrationReportFailed(&'a str),
    /// Told to every orchestration task: it may ask the user (AskLevel::Essential).
    OrchestrationCanAsk,
    /// The same, when the user wants to be asked whenever in doubt.
    OrchestrationAskWhenUnsure,
    /// Told when the user wants no questions: nobody answers.
    OrchestrationNoAsking,
    /// Heads the answers the user gave before planning.
    OrchestrationClarifications,
    OrchestrationQuestionClosed,
    /// who answered, the model, what it said
    OrchestrationServiceBlocked(&'a str, &'a str, &'a str),
    /// the folder
    OrchestrationNoFolder(&'a str),
    OrchestrationFolderRequired,
    OrchestrationNotFound,
    /// Approving, resuming or resolving something its state doesn't allow.
    OrchestrationWrongState,
    OrchestrationEmptyPlan,
    OrchestrationSaveFailed(&'a str),
    /// Notes an orchestration is left with (see orchestration/executor.rs).
    OrchestrationStopped,
    OrchestrationInterrupted,
    /// what it spent, the budget
    OrchestrationOverBudget(&'a str, &'a str),
    OrchestrationBlocked,
    /// the supervisor's error
    OrchestrationNoReview(&'a str),
    /// The task an orchestration's agent stands for between tasks.
    OrchestrationAgentTask,
    /// Labels around what an agent of an orchestration is given: the line
    /// before "done when", the heading of the results it builds on, and the
    /// one over its own failed attempt.
    OrchestrationDoneWhen,
    /// The folders an orchestration's agent may read besides its own (one
    /// per line).
    OrchestrationReadDirs(&'a str),
    OrchestrationBuildsOn,
    OrchestrationLastAttempt,
    /// The names of a kanban board's column agents (the board's name).
    KanbanWorkAgent(&'a str),
    KanbanReviewAgent(&'a str),
    KanbanSummaryAgent(&'a str),
    /// The task a board's agent stands for between tasks.
    KanbanAgentTask,
    /// Labels and instructions around what a board's agent is given.
    KanbanSuccessCriteria,
    KanbanTags,
    /// the branch
    KanbanOnBranch(&'a str),
    KanbanWorkHowTo,
    KanbanReviewHowTo,
    KanbanSummaryHowTo,
    KanbanWorkSummary,
    KanbanReviewNotes,
    KanbanUserInstructions,
    KanbanDependsOn,
    KanbanPreviousLog,
    /// the error
    KanbanSaveFailed(&'a str),
    /// the port
    KanbanNoServer(u16),
    KanbanNotFound,
    KanbanTaskNotFound,
    KanbanNotARepo,
    KanbanNameRequired,
    /// Changing the folder or the mode while tasks run.
    KanbanBusy,
    KanbanTitleRequired,
    KanbanNoteRequired,
    KanbanTooManyTasks,
    /// Moving a task under way without cancelling it.
    KanbanTaskRunning,
    /// Why a task waits for the user (see kanban/driver.rs): cancelled, a run
    /// that failed (why), sent back too often (how many times), no verdict.
    KanbanCancelled,
    KanbanRunFailed(&'a str),
    KanbanTooManyRounds(&'a str),
    KanbanNoVerdict,
    /// the error
    KanbanWorktreeFailed(&'a str),
    KanbanNotMergeable,
    KanbanBadBranch,
    /// what git said
    KanbanMergeFailed(&'a str),
    GitNotFound,
    GitNotARepo,
    /// (file, parse error)
    HarnessInvalid(&'a str, &'a str),
    /// (OS error)
    HarnessWriteFailed(&'a str),
    HarnessAssistBusy,
    HarnessAssistCancelled,
    HarnessAssistTimedOut,
    /// (error)
    HarnessAssistFailed(&'a str),
    /// (file)
    HarnessFileTooLong(&'a str),
    HarnessNothingToUnify,
    /// (file)
    HarnessNotAnInstructionFile(&'a str),
    /// (file)
    HarnessChangedMeanwhile(&'a str),
    /// Another action is still running on the repository.
    GitBusy,
    /// what went wrong
    GitFailed(&'a str),
    GitTimedOut,
    /// what git said
    GitNeedsCredentials(&'a str),
    GitCancelled,
    GitBranchNameInvalid(&'a str),
    GitNoUpstream,
    GitNoRemote,
    GitDetached,
    GitCommitNeedsMessage,
    WorktreeMainOnOtherBranch(&'a str, &'a str),
    WorktreeNeedsName,
    WorktreeNotFound,
    WorktreeNothingToMerge,
    /// The service's CLI: gh or glab.
    PrCliMissing(&'a str),
    PrNotSignedIn(&'a str),
    PrUnreadable(&'a str),
    /// what the CLI said
    PrFailed(&'a str),
    PrUnsupported,
    PrNeedsTitle,
    GitReviewBusy,
    /// why
    GitReviewFailed(&'a str),
    GitReviewNothing,
    GitReviewCancelled,
    GitReviewTimedOut,
    GitReviewUnavailable,
    GitReviewNoBase,
    GitReviewGone,
    GitReviewFixNeedsEdit,
    GitReviewAgentGone,
    GitReviewNoPr,
    GitReviewCommentTitle,
    GitReviewSerious,
    GitReviewWarning,
    GitReviewSuggestion,
}

pub fn tr(msg: Msg) -> String {
    tr_in(current(), msg)
}

fn tr_in(lang: Lang, msg: Msg) -> String {
    use Lang::{En, Es};
    use Msg::*;

    match (msg, lang) {
        (PreferencesTitle, Es) => "Preferencias".into(),
        (PreferencesTitle, En) => "Preferences".into(),

        (HomeDirNotFound, Es) => "No se encontró el directorio home".into(),
        (HomeDirNotFound, En) => "Couldn't find the home directory".into(),

        (NotAJsonObject(file), Es) => format!("{file} no contiene un objeto JSON"),
        (NotAJsonObject(file), En) => format!("{file} doesn't contain a JSON object"),

        (HooksNotAnObject, Es) => "\"hooks\" no es un objeto".into(),
        (HooksNotAnObject, En) => "\"hooks\" isn't an object".into(),

        (HooksEventNotAList(event), Es) => format!("\"hooks.{event}\" no es una lista"),
        (HooksEventNotAList(event), En) => format!("\"hooks.{event}\" isn't a list"),

        (OhMyPoshNoBinary, Es) => "Oh My Posh no tiene un binario para esta plataforma".into(),
        (OhMyPoshNoBinary, En) => "Oh My Posh has no binary for this platform".into(),

        (StarshipNoBinary, Es) => "Starship no tiene un binario para esta plataforma".into(),
        (StarshipNoBinary, En) => "Starship has no binary for this platform".into(),

        (StarshipNotInstalled, Es) => "Starship no está instalado".into(),
        (StarshipNotInstalled, En) => "Starship isn't installed".into(),

        (InvalidThemeName(theme), Es) => format!("Nombre de tema inválido: {theme}"),
        (InvalidThemeName(theme), En) => format!("Invalid theme name: {theme}"),

        (FontFileNotFound(family), Es) => format!("No se encontró el archivo de fuente para \"{family}\""),
        (FontFileNotFound(family), En) => format!("Couldn't find the font file for \"{family}\""),

        (ClaudeCliNotFound, Es) => "No se encontró el CLI de Claude Code".into(),
        (ClaudeCliNotFound, En) => "Couldn't find the Claude Code CLI".into(),

        (CodexCliNotFound, Es) => "No se encontró el CLI de Codex".into(),
        (CodexCliNotFound, En) => "Couldn't find the Codex CLI".into(),
        (GeminiCliNotFound, Es) => "No se encontró Gemini CLI".into(),
        (GeminiCliNotFound, En) => "Couldn't find Gemini CLI".into(),
        (CopilotCliNotFound, Es) => "No se encontró Copilot CLI".into(),
        (CopilotCliNotFound, En) => "Couldn't find Copilot CLI".into(),
        (GrokCliNotFound, Es) => "No se encontró Grok".into(),
        (GrokCliNotFound, En) => "Couldn't find Grok".into(),
        (OpenCodeCliNotFound, Es) => "No se encontró OpenCode".into(),
        (OpenCodeCliNotFound, En) => "Couldn't find OpenCode".into(),
        (AntigravityCliNotFound, Es) => "No se encontró Antigravity CLI".into(),
        (AntigravityCliNotFound, En) => "Couldn't find Antigravity CLI".into(),
        (OpenCodeJsoncConfig(file), Es) => format!("La configuración de OpenCode está en «{file}», con comentarios que Termo no puede conservar al editarla. Agregá el servidor ahí, bajo \"mcp\"."),
        (HookFileNotOurs(file), Es) => format!("Ya hay un archivo «{file}» que no es de Termo: no se reemplaza."),
        (HookFileNotOurs(file), En) => format!("There's already a file “{file}” that isn't Termo's: it isn't replaced."),
        (OpenCodeJsoncConfig(file), En) => format!("OpenCode's config is in “{file}”, with comments Termo can't keep when editing it. Add the server there, under \"mcp\"."),
        (LocalOllamaError(detail), Es) => format!("Ollama respondió con un error: {detail}"),
        (LocalOllamaError(detail), En) => format!("Ollama answered with an error: {detail}"),
        (LocalOllamaUnreachable(detail), Es) => format!("No se pudo hablar con Ollama: {detail}"),
        (LocalOllamaUnreachable(detail), En) => format!("Couldn't reach Ollama: {detail}"),
        (LocalBadModelName(name), Es) => format!("«{name}» no es un nombre de modelo válido."),
        (LocalBadModelName(name), En) => format!("“{name}” isn't a valid model name."),
        (LocalPullCancelled, Es) => "Descarga cancelada. Lo bajado queda guardado: si la retomás, sigue desde ahí.".into(),
        (LocalPullCancelled, En) => "Download cancelled. What was downloaded is kept: starting it again picks up from there.".into(),
        (LocalPullIncomplete, Es) => "La descarga se cortó antes de terminar. Volvé a intentar: sigue desde donde quedó.".into(),
        (LocalPullIncomplete, En) => "The download stopped before finishing. Try again: it picks up where it left off.".into(),
        (LocalOllamaNotInstalled, Es) => "Ollama no está instalado en este equipo.".into(),
        (LocalOllamaNotInstalled, En) => "Ollama isn't installed on this computer.".into(),
        (LocalOllamaStartFailed(detail), Es) => format!("No se pudo iniciar Ollama: {detail}"),
        (LocalOllamaStartFailed(detail), En) => format!("Couldn't start Ollama: {detail}"),
        (LocalOllamaNoAnswer, Es) => "no respondió en 30 segundos".into(),
        (LocalOllamaNoAnswer, En) => "it didn't answer within 30 seconds".into(),
        (LocalInstallBusy, Es) => "Ya hay una instalación de Ollama en curso.".into(),
        (LocalInstallBusy, En) => "Ollama is already being installed.".into(),
        (LocalInstallLinux, Es) => "En Linux, Ollama se instala con su script oficial, que pide tu contraseña: corré el comando que se muestra en una consola.".into(),
        (LocalInstallLinux, En) => "On Linux, Ollama installs with its official script, which asks for your password: run the command shown in a console.".into(),
        (LocalInstallCancelled, Es) => "Instalación cancelada.".into(),
        (LocalInstallCancelled, En) => "Installation cancelled.".into(),
        (LocalInstallFailed(detail), Es) => format!("No se pudo instalar Ollama: {detail}"),
        (LocalInstallFailed(detail), En) => format!("Couldn't install Ollama: {detail}"),
        (LocalMoveBusy, Es) => "Ya se están moviendo los modelos.".into(),
        (LocalMoveBusy, En) => "The models are already being moved.".into(),
        (LocalRemoteHost, Es) => "Ollama está en otro equipo: la carpeta de modelos se cambia allá.".into(),
        (LocalRemoteHost, En) => "Ollama is on another computer: its models folder is changed there.".into(),
        (LocalRemoteStop, Es) => "Ollama está en otro equipo: se detiene allá.".into(),
        (LocalRemoteStop, En) => "Ollama is on another computer: it's stopped there.".into(),
        (LocalNotEnoughSpace(needed, free), Es) => format!("No hay lugar: hacen falta {needed} y en ese disco quedan {free}."),
        (LocalNotEnoughSpace(needed, free), En) => format!("Not enough space: it needs {needed} and that disk has {free} left."),
        (LocalMoveFailed(detail), Es) => format!("No se pudieron mover los modelos: {detail}. Quedaron donde estaban."),
        (LocalMoveFailed(detail), En) => format!("Couldn't move the models: {detail}. They're still where they were."),
        (LocalMoveLostModels(names), Es) => format!("Después de moverlos, Ollama no encontró: {names}. Se volvió a la carpeta anterior, que sigue intacta."),
        (LocalMoveLostModels(names), En) => format!("After moving them, Ollama didn't find: {names}. Went back to the previous folder, which is untouched."),
        (LocalMoveCancelled, Es) => "Se canceló el traslado. Los modelos siguen donde estaban.".into(),
        (LocalMoveCancelled, En) => "Moving was cancelled. The models are still where they were.".into(),
        (LocalMoveCorrupt(file), Es) => format!("La copia de «{file}» no coincide con el original. No se movió nada."),
        (LocalAgentsBusy, Es) => "Ya hay agentes usando los modelos locales: este espera su turno.".into(),
        (LocalModelNote, Es) => "En tu equipo: gratis, más lento".into(),
        (LocalModelNote, En) => "On your computer: free, slower".into(),
        (LocalAgentsBusy, En) => "Other agents are using the local models: this one waits its turn.".into(),
        (LocalMoveCorrupt(file), En) => format!("The copy of “{file}” doesn't match the original. Nothing was moved."),
        (NpmNotFound, Es) => "No se encontró npm. Instalá Node.js y volvé a intentar.".into(),
        (NpmNotFound, En) => "Couldn't find npm. Install Node.js and try again.".into(),
        (AgentInstallBusy, Es) => "Ya hay una instalación en curso.".into(),
        (AgentInstallBusy, En) => "Another install is already running.".into(),
        (AgentInstallCancelled, Es) => "Instalación cancelada.".into(),
        (AgentInstallCancelled, En) => "Install cancelled.".into(),
        (AgentInstallBadFolder(dir), Es) => format!("No se puede instalar en «{dir}»: tiene que ser una carpeta con ruta completa en la que se pueda escribir."),
        (AgentInstallBadFolder(dir), En) => format!("Can't install into “{dir}”: it has to be a folder with a full path that can be written to."),
        (AgentInstallFailed(detail), Es) => format!("npm no pudo instalarlo:\n{detail}"),
        (AgentInstallFailed(detail), En) => format!("npm couldn't install it:\n{detail}"),
        (AgentInstallNoPermission(detail), Es) => format!("npm no tiene permiso para escribir en esa carpeta. Elegí una carpeta tuya, por ejemplo ~/.local, y probá de nuevo. No hace falta sudo.\n{detail}"),
        (AgentInstallNoPermission(detail), En) => format!("npm isn't allowed to write to that folder. Choose a folder of your own, such as ~/.local, and try again. There's no need for sudo.\n{detail}"),
        (AgentInstalledNotFound(tool), Es) => format!("npm terminó bien, pero no aparece el comando «{tool}» en la carpeta donde se instaló."),
        (AgentInstalledNotFound(tool), En) => format!("npm finished, but the “{tool}” command isn't in the folder it installed into."),

        (MarketplaceCommandFailed(detail), Es) => format!("Falló el comando: {detail}"),
        (MarketplaceCommandFailed(detail), En) => format!("The command failed: {detail}"),

        (InvalidComponentName(name), Es) => format!("Nombre de componente inválido: \"{name}\""),
        (InvalidComponentName(name), En) => format!("Invalid component name: \"{name}\""),

        (CodexHasNoPlugins, Es) => "Codex no tiene sistema de plugins".into(),
        (CodexHasNoPlugins, En) => "Codex has no plugin system".into(),

        (McpRegistryUnreachable(detail), Es) => format!("No se pudo consultar el registro de MCP: {detail}"),
        (McpRegistryUnreachable(detail), En) => format!("Couldn't reach the MCP registry: {detail}"),

        (McpNameTaken(name, agent), Es) => format!(
            "Ya hay otro servidor llamado \"{name}\" en {agent}. Quitalo o renombralo ahí antes de instalar este."
        ),
        (McpNameTaken(name, agent), En) => format!(
            "There's already another server called \"{name}\" in {agent}. Remove or rename it there before installing this one."
        ),
        (SourceKeyMissing, Es) => "Esta fuente ahora pide una API key. Cargala en Preferencias → Marketplace.".into(),
        (SourceKeyMissing, En) => "This source now asks for an API key. Add it in Preferences → Marketplace.".into(),
        (SourceKeyInvalid, Es) => "Eso no parece una API key: tiene que ser un solo texto, sin espacios.".into(),
        (SourceKeyInvalid, En) => "That doesn't look like an API key: it has to be one piece of text, with no spaces.".into(),
        (SourceNeedsNoKey, Es) => "Esta fuente no usa API key.".into(),
        (SourceNeedsNoKey, En) => "This source takes no API key.".into(),
        (SourceKeyNotSaved(error), Es) => format!("No se pudo guardar la key en el llavero del sistema: {error}"),
        (SourceKeyNotSaved(error), En) => format!("Couldn't save the key in the system keychain: {error}"),
        (SmitheryKeyRejected, Es) => "Smithery rechazó la API key. Revisala en Preferencias → Marketplace.".into(),
        (SmitheryKeyRejected, En) => "Smithery turned the API key down. Check it in Preferences → Marketplace.".into(),
        (SmitheryNotFound, Es) => "Smithery no tiene ese servidor.".into(),
        (SmitheryNotFound, En) => "Smithery doesn't have that server.".into(),
        (SmitheryRateLimited, Es) => "Smithery está limitando los pedidos de tu key. Probá de nuevo en un rato.".into(),
        (SmitheryRateLimited, En) => "Smithery is limiting your key's requests. Try again in a while.".into(),
        (SmitheryUnreachable(error), Es) => format!("No se pudo consultar Smithery: {error}"),
        (SmitheryUnreachable(error), En) => format!("Couldn't reach Smithery: {error}"),
        (McpCodexHeadersUnsupported, Es) =>
            "Este servidor necesita encabezados personalizados, y el CLI de Codex todavía no tiene forma de recibirlos (solo admite un token de portador leído de una variable de entorno)".into(),
        (McpCodexHeadersUnsupported, En) =>
            "This server needs custom headers, and the Codex CLI has no way to take them yet (it only accepts a bearer token read from an environment variable)".into(),

        (UnsafeMcpLaunchValue(value), Es) =>
            format!("El registro de MCP declaró un valor de lanzamiento con forma de opción de línea de comandos (\"{value}\"): no se instala, por seguridad"),
        (UnsafeMcpLaunchValue(value), En) =>
            format!("The MCP registry declared a launch value shaped like a command-line flag (\"{value}\"): not installing it, for safety"),

        (UnsafeMcpRemoteUrl(url), Es) =>
            format!("La URL de este servidor MCP no es http(s) (\"{url}\"): no se instala, por seguridad"),
        (UnsafeMcpRemoteUrl(url), En) =>
            format!("This MCP server's URL isn't http(s) (\"{url}\"): not installing it, for safety"),

        (FolderUnreadable(folder, error), Es) => format!("No se puede abrir {folder}: {error}"),
        (FolderUnreadable(folder, error), En) => format!("Can't open {folder}: {error}"),

        (FolderNameInvalid(name), Es) => {
            format!("\"{name}\" no es un nombre de carpeta válido (sin / \\ : * ? \" < > | ni nombres reservados)")
        }
        (FolderNameInvalid(name), En) => {
            format!("\"{name}\" isn't a valid folder name (no / \\ : * ? \" < > | or reserved names)")
        }

        (FolderExists(name), Es) => format!("Ya existe una carpeta \"{name}\" acá"),
        (FolderExists(name), En) => format!("A folder named \"{name}\" already exists here"),

        (FolderCreateFailed(name, error), Es) => format!("No se pudo crear \"{name}\": {error}"),
        (FolderCreateFailed(name, error), En) => format!("Couldn't create \"{name}\": {error}"),

        (FileReadFailed(name, error), Es) => format!("No se pudo abrir \"{name}\": {error}"),
        (FileReadFailed(name, error), En) => format!("Couldn't open \"{name}\": {error}"),

        (FileTooLarge(name, limit), Es) => format!("\"{name}\" pesa más de {limit} MB: es demasiado grande para abrirlo acá"),
        (FileTooLarge(name, limit), En) => format!("\"{name}\" is over {limit} MB: too large to open here"),

        (FileNotText(name), Es) => format!("\"{name}\" no es un archivo de texto"),
        (FileNotText(name), En) => format!("\"{name}\" isn't a text file"),

        (FileWriteFailed(name, error), Es) => format!("No se pudo guardar \"{name}\": {error}"),
        (FileWriteFailed(name, error), En) => format!("Couldn't save \"{name}\": {error}"),

        (AgentTaskMissing, Es) => "El agente no tiene una tarea para hacer".into(),
        (AgentTaskMissing, En) => "The agent has no task to do".into(),

        (AgentAlreadyRunning, Es) => "El agente ya está corriendo".into(),
        (AgentAlreadyRunning, En) => "The agent is already running".into(),

        (AgentWorkDirMissing(dir), Es) => format!("No existe la carpeta de trabajo \"{dir}\""),
        (AgentWorkDirMissing(dir), En) => format!("The working folder \"{dir}\" doesn't exist"),

        (AgentRunFailed(error), Es) => format!("No se pudo iniciar el agente: {error}"),
        (AgentRunFailed(error), En) => format!("Couldn't start the agent: {error}"),

        (AgentSaveFailed(error), Es) => format!("No se pudo guardar el agente: {error}"),
        (AgentSaveFailed(error), En) => format!("Couldn't save the agent: {error}"),

        (AgentStopped, Es) => "Detenido a mano".into(),
        (AgentStopped, En) => "Stopped by hand".into(),

        (AgentTimedOut(minutes), Es) => format!("Se cortó a los {minutes} min (el límite de tiempo)"),
        (AgentTimedOut(minutes), En) => format!("Cut off after {minutes} min (the time limit)"),

        (AgentNotifySuccess(name), Es) => format!("{name} terminó"),
        (AgentNotifySuccess(name), En) => format!("{name} finished"),
        (AgentNotifyFailed(name), Es) => format!("{name} falló"),
        (AgentNotifyFailed(name), En) => format!("{name} failed"),
        (AgentNotifyQuestion(name), Es) => format!("{name} tiene una pregunta"),
        (AgentNotifyQuestion(name), En) => format!("{name} has a question"),
        (OrchestrationNotifyQuestion(agent, name), Es) => format!("{agent} tiene una pregunta · {name}"),
        (OrchestrationNotifyQuestion(agent, name), En) => format!("{agent} has a question · {name}"),
        (OrchestrationNotifyDone(name), Es) => format!("{name}: terminó"),
        (OrchestrationNotifyDone(name), En) => format!("{name}: done"),
        (OrchestrationNotifyAwaitingApproval(name), Es) => format!("{name}: necesita tu aprobación"),
        (OrchestrationNotifyAwaitingApproval(name), En) => format!("{name}: needs your approval"),
        (OrchestrationNotifyPaused(name), Es) => format!("{name}: en pausa por presupuesto"),
        (OrchestrationNotifyPaused(name), En) => format!("{name}: paused over budget"),
        (OrchestrationNotifyFailed(name), Es) => format!("{name}: falló"),
        (OrchestrationNotifyFailed(name), En) => format!("{name}: failed"),

        (AgentsHostDown, Es) => "Los agentes en segundo plano no responden. Probá de nuevo en un momento.".into(),
        (AgentsHostDown, En) => "The background agents aren't answering. Try again in a moment.".into(),
        (AgentsHostBusy, Es) => "Hay agentes trabajando: esperá a que terminen para cambiar dónde corren.".into(),
        (AgentsHostBusy, En) => "Agents are at work: wait for them to finish to change where they run.".into(),
        (AgentsHostStartFailed(error), Es) => format!("No se pudieron arrancar los agentes en segundo plano: {error}"),
        (AgentsHostStartFailed(error), En) => format!("The background agents couldn't start: {error}"),

        (AgentExitedWith(code), Es) => format!("Terminó con el código {code}"),
        (AgentExitedWith(code), En) => format!("Exited with code {code}"),

        (AgentSecretFailed(error), Es) => format!("No se pudo guardar el secreto en el llavero del sistema: {error}"),
        (AgentSecretFailed(error), En) => format!("Couldn't store the secret in the system keychain: {error}"),

        (AgentDraftFailed(error), Es) => format!("No se pudo armar el agente con IA: {error}"),
        (AgentDraftFailed(error), En) => format!("Couldn't build the agent with AI: {error}"),

        (AgentGithubNeedsRepo, Es) => "Para llevarlo a GitHub, la carpeta de trabajo del agente tiene que ser un repositorio de git".into(),
        (AgentGithubNeedsRepo, En) => "To take it to GitHub, the agent's working folder has to be a git repository".into(),

        (AgentGithubClaudeOnly, Es) => "Por ahora solo los agentes con Claude Code pueden correr en GitHub Actions".into(),
        (AgentGithubClaudeOnly, En) => "For now only Claude Code agents can run on GitHub Actions".into(),

        (AgentGithubWriteFailed(error), Es) => format!("No se pudo escribir el workflow: {error}"),
        (AgentGithubWriteFailed(error), En) => format!("Couldn't write the workflow: {error}"),

        (AgentConnectorIncomplete, Es) => "Falta el comando que inicia el conector".into(),
        (AgentConnectorIncomplete, En) => "The command that starts the connector is missing".into(),

        (AgentConnectorBadName(name), Es) => format!("\"{name}\" no sirve como nombre: usá letras, números y _ (o - en un header)"),
        (AgentGitNotRepo(dir), Es) => format!("\"{dir}\" no es un repositorio de git"),
        (AgentGitNotRepo(dir), En) => format!("\"{dir}\" isn't a git repository"),

        (AgentHookFailed(error), Es) => format!("No se pudo instalar el hook de git: {error}"),
        (AgentHookFailed(error), En) => format!("Couldn't install the git hook: {error}"),

        (AgentImportNotAgent, Es) => "El archivo no es un agente exportado desde Termo".into(),
        (AgentImportNotAgent, En) => "The file isn't an agent exported from Termo".into(),

        (AgentImportTooNew, Es) => "El agente se exportó desde una versión más nueva de Termo: actualizá la app para importarlo".into(),
        (AgentImportTooNew, En) => "The agent was exported from a newer Termo: update the app to import it".into(),

        (AgentFileFailed(file, error), Es) => format!("No se pudo usar el archivo \"{file}\": {error}"),
        (AgentFileFailed(file, error), En) => format!("Couldn't use the file \"{file}\": {error}"),
        (AgentBadConnectorName(name), Es) => {
            format!("\"{name}\" no sirve como nombre de conector: usá letras, números, - y _")
        }
        (AgentBadConnectorName(name), En) => format!("\"{name}\" can't be a connector's name: use letters, digits, - and _"),
        (AgentBadVariable(name), Es) => format!(
            "\"{name}\" no puede ser una variable de un conector ni de un secreto: no es un nombre válido o cambia cómo arranca un programa"
        ),
        (AgentBadVariable(name), En) => format!(
            "\"{name}\" can't be a connector's or a secret's variable: it isn't a valid name, or it changes how a program starts"
        ),
        (AgentBadModel(model), Es) => format!("\"{model}\" no es un nombre de modelo"),
        (AgentBadModel(model), En) => format!("\"{model}\" isn't a model's name"),
        (AgentFavoriteInvalid, Es) => "Esta sesión no se puede guardar en favoritos: no es de un agente conocido o su identificador no se puede reabrir.".into(),
        (AgentFavoriteInvalid, En) => "This session can't be saved as a favorite: it isn't from a known agent or its id can't be reopened.".into(),
        (AgentLaunchUnsafePath(path), Es) => format!(
            "No se abrió el agente: está instalado en una ruta con caracteres que la consola leería como comandos ({path}). Abrilo escribiendo su nombre en una consola."
        ),
        (AgentLaunchUnsafePath(path), En) => format!(
            "The agent didn't open: it's installed under a path with characters the console would read as commands ({path}). Open it by typing its name in a console."
        ),
        (AgentImportRejected(agent, why), Es) => format!("No se importó nada: el agente \"{agent}\" trae algo no permitido. {why}"),
        (AgentImportRejected(agent, why), En) => {
            format!("Nothing was imported: the agent \"{agent}\" holds something not allowed. {why}")
        }

        (ProjectDailyLimit(runs), Es) => format!("El proyecto ya hizo sus {runs} corridas automáticas de hoy"),
        (ProjectDailyLimit(runs), En) => format!("The project already made its {runs} automatic runs for today"),

        (ProjectNotFound, Es) => "El proyecto ya no existe".into(),
        (ProjectNotFound, En) => "The project no longer exists".into(),

        (TeamStepPlan, Es) => "Diseñá un plan y repartí el trabajo por especialidad sin ejecutar los cambios.".into(),
        (TeamStepPlan, En) => "Plan the work and divide it by specialty without making changes.".into(),
        (TeamStepWork, Es) => "Completá tu parte del objetivo según tu especialidad y los resultados previos.".into(),
        (TeamStepWork, En) => "Complete your part of the objective using your specialty and previous results.".into(),
        (TeamStepSynthesize, Es) => "Integrá los resultados, explicá desacuerdos y entregá una respuesta final.".into(),
        (TeamStepSynthesize, En) => "Combine the findings, explain disagreements and deliver a final answer.".into(),
        (TeamStepReview, Es) => "Contrastá tu propuesta con la de tu par. Devolvé una propuesta revisada y riesgos.".into(),
        (TeamStepReview, En) => "Compare your proposal with your peer’s. Return a revised proposal and risks.".into(),
        (TeamStepArgue, Es) => "Cuestioná los argumentos previos con evidencia y revisá tu postura.".into(),
        (TeamStepArgue, En) => "Challenge previous arguments with evidence and revise your position.".into(),
        (TeamStepJudge, Es) => "Elegí la mejor propuesta según calidad, costo y riesgo. Justificá la elección.".into(),
        (TeamStepJudge, En) => "Choose the best proposal by quality, cost and risk. Justify your choice.".into(),
        (TeamStepVote, Es) => "Votá por una propuesta identificando su paso original y explicá tu voto. Incluí el texto elegido.".into(),
        (TeamStepVote, En) => "Vote for one proposal by original step number and explain why. Include the selected text.".into(),
        (TeamStepPropose, Es) => "Proponé una solución independiente con evidencia y riesgos.".into(),
        (TeamStepPropose, En) => "Propose an independent solution with evidence and risks.".into(),
        (TeamStepTally, Es) => "Contá los votos, resolvé empates con argumentos y resumí la propuesta ganadora.".into(),
        (TeamStepTally, En) => "Count votes, explain any tie break and summarize the winning proposal.".into(),
        (TeamStepSlice, Es) => "Dividí el objetivo en partes iguales en orden natural y resolvé solo la parte indicada.".into(),
        (TeamStepSlice, En) => "Split the objective evenly in natural order and solve only the indicated part.".into(),
        (TeamStepVerify, Es) => "Revisá el trabajo completo contra el objetivo. Indicá qué comprobaste, qué falta y si lo aprobás. Entregá el resultado final junto al informe de QA.".into(),
        (TeamSecurity, Es) => "Revisá los permisos, el manejo de datos y los riesgos de seguridad del resultado. Indicá qué queda por resolver.".into(),
        (TeamSecurity, En) => "Review permissions, data handling and security risks in the result. Identify remaining concerns.".into(),
        (TeamFix, Es) => "Corregí los problemas de la revisión anterior dentro del alcance de tu tarea original. Detallá lo que verificaste.".into(),
        (TeamFix, En) => "Address the review findings within the scope of your original assignment. Explain what you verified.".into(),
        (TeamLesson, Es) => "Aprendizaje".into(),
        (TeamLesson, En) => "Lesson".into(),
        (TeamStepVerify, En) => "Review the complete work against the objective. State what you checked, what remains and whether you approve. Deliver the final result with your QA report.".into(),
        (TeamUnavailable, Es) => "El equipo o el destinatario no está disponible. Revisá los permisos y los miembros activos.".into(),
        (AgentReadFolder(dir), Es) => format!("Solicita leer la carpeta {dir} durante esta ejecución."),
        (AgentReadFolder(dir), En) => format!("Requests read access to {dir} for this run."),
        (AgentFolderAllowed, Es) => "Lectura autorizada para esta ejecución.".into(),
        (AgentFolderAllowed, En) => "Read access approved for this run.".into(),
        (AgentFolderDenied, Es) => "Lectura denegada.".into(),
        (AgentFolderDenied, En) => "Read access denied.".into(),
        (TeamUnavailable, En) => "Team or recipient unavailable. Check permissions and active members.".into(),
        (TeamMessageInvalid, Es) => "Escribí un mensaje de hasta 8.000 caracteres.".into(),
        (TeamMessageInvalid, En) => "Enter a message of up to 8,000 characters.".into(),
        (ProjectNoEntry, Es) => "Elegí el agente de entrada del proyecto en su configuración".into(),
        (ProjectNoEntry, En) => "Choose the project's entry agent in its settings".into(),

        (ProjectDraftFailed(error), Es) => format!("No se pudo armar el proyecto con IA: {error}"),
        (ProjectDraftFailed(error), En) => format!("Couldn't build the project with AI: {error}"),

        (ProjectImproveFailed(error), Es) => format!("No se pudieron pensar mejoras: {error}"),
        (ProjectImproveFailed(error), En) => format!("Couldn't come up with improvements: {error}"),

        (ProjectImportNotProject, Es) => "El archivo no es un proyecto exportado desde Termo".into(),
        (ProjectImportNotProject, En) => "The file isn't a project exported from Termo".into(),

        (ProjectVersionMissing, Es) => "Esa versión del proyecto ya no está".into(),
        (ProjectVersionMissing, En) => "That version of the project is gone".into(),

        (KeepAwakeFailed(error), Es) => format!("No se pudo mantener la computadora despierta: {error}"),
        (KeepAwakeFailed(error), En) => format!("Couldn't keep the computer awake: {error}"),

        (KeepAwakeReason, Es) => "Termo mantiene la computadora despierta".into(),
        (KeepAwakeReason, En) => "Termo is keeping the computer awake".into(),

        (OrchestrationPlanFailed(error), Es) => format!("No se pudo armar el plan: {error}"),
        (OrchestrationPlanFailed(error), En) => format!("Couldn't build the plan: {error}"),
        (OrchestrationReportFailed(error), Es) => format!("No se pudo escribir el informe final: {error}"),
        (OrchestrationReportFailed(error), En) => format!("Couldn't write the final report: {error}"),
        (OrchestrationCanAsk, Es) => "Si te encontrás con una decisión que le corresponde al usuario y cambia el resultado (un enfoque u otro, el alcance, qué hacer con lo que ya existe), preguntale con la herramienta ask_user de Termo en vez de suponer. Para lo demás, decidí vos y seguí.".into(),
        (OrchestrationCanAsk, En) => "If you hit a decision that is the user's to make and changes the result (one approach or another, the scope, what to do with what already exists), ask them with Termo's ask_user tool instead of assuming. For everything else, decide yourself and go on.".into(),
        (OrchestrationAskWhenUnsure, Es) => "Cuando haya más de una forma razonable de hacer algo y la elección cambie algo que el usuario va a notar (el enfoque, el alcance, nombres o comportamiento visibles, qué hacer con lo que ya existe), preguntale con la herramienta ask_user de Termo en vez de suponer. Una pregunta por vez, con el contexto y las opciones. Los detalles internos decidilos vos.".into(),
        (OrchestrationAskWhenUnsure, En) => "When there's more than one reasonable way to do something and the choice changes something the user will notice (the approach, the scope, visible names or behavior, what to do with what already exists), ask them with Termo's ask_user tool instead of assuming. One question at a time, with the context and the options. Decide internal details yourself.".into(),
        (OrchestrationNoAsking, Es) => "Nadie va a responder preguntas durante esta tarea: decidí vos con tu mejor criterio, seguí, y decí claramente en tu respuesta final qué supusiste.".into(),
        (OrchestrationNoAsking, En) => "Nobody will answer questions during this task: decide yourself with your best judgment, go on, and say clearly in your final answer what you assumed.".into(),
        (OrchestrationClarifications, Es) => "Aclaraciones del usuario:".into(),
        (OrchestrationClarifications, En) => "The user's clarifications:".into(),
        (OrchestrationServiceBlocked(service, model, message), Es) => format!(
            "En pausa: {service} rechazó el pedido con el modelo {model}, por la cuenta o el servicio y no por la tarea. Cambiá el modelo del agente (Editar plan) o esperá a que se resuelva, y reanudá. Respuesta: {message}"
        ),
        (OrchestrationServiceBlocked(service, model, message), En) => format!(
            "Paused: {service} turned the request down with model {model}, because of the account or the service rather than the task. Change the agent's model (Edit plan) or wait for it to clear, then resume. Response: {message}"
        ),
        (OrchestrationQuestionClosed, Es) => "Esa pregunta ya no espera respuesta: el agente terminó o siguió sin ella.".into(),
        (OrchestrationQuestionClosed, En) => "That question isn't waiting any more: the agent finished or went on without it.".into(),
        (OrchestrationNoFolder(path), Es) => format!("La carpeta no existe: {path}"),
        (OrchestrationNoFolder(path), En) => format!("The folder doesn't exist: {path}"),
        (OrchestrationFolderRequired, Es) => "Elegí la carpeta del proyecto: los agentes trabajan ahí".into(),
        (OrchestrationFolderRequired, En) => "Choose the project's folder: the agents work there".into(),
        (OrchestrationNotFound, Es) => "La orquestación ya no existe".into(),
        (OrchestrationNotFound, En) => "The orchestration no longer exists".into(),
        (OrchestrationWrongState, Es) => "La orquestación ya no está en ese estado".into(),
        (OrchestrationWrongState, En) => "The orchestration is no longer in that state".into(),
        (OrchestrationEmptyPlan, Es) => "El plan no tiene tareas para ejecutar".into(),
        (OrchestrationEmptyPlan, En) => "The plan has no tasks to run".into(),
        (OrchestrationSaveFailed(error), Es) => format!("No se pudo guardar la orquestación: {error}"),
        (OrchestrationSaveFailed(error), En) => format!("Couldn't save the orchestration: {error}"),
        (OrchestrationStopped, Es) => "Detenida. Podés reanudarla cuando quieras.".into(),
        (OrchestrationStopped, En) => "Stopped. You can resume it whenever you like.".into(),
        (OrchestrationInterrupted, Es) => "Termo se cerró mientras corría. Podés reanudarla.".into(),
        (OrchestrationInterrupted, En) => "Termo was closed while it ran. You can resume it.".into(),
        (OrchestrationOverBudget(spent, budget), Es) => {
            format!("En pausa: lleva gastados {spent} y el presupuesto es {budget}. Subí el presupuesto para seguir.")
        }
        (OrchestrationOverBudget(spent, budget), En) => {
            format!("Paused: it has spent {spent} and the budget is {budget}. Raise the budget to go on.")
        }
        (OrchestrationBlocked, Es) => "Hay tareas que fallaron y nada más para ejecutar.".into(),
        (OrchestrationBlocked, En) => "Some tasks failed and there's nothing else to run.".into(),
        (OrchestrationNoReview(error), Es) => format!("El orquestador no pudo revisar el plan: {error}"),
        (OrchestrationNoReview(error), En) => format!("The orchestrator couldn't review the plan: {error}"),
        (OrchestrationAgentTask, Es) => "Hacé la tarea que te asigne el orquestador.".into(),
        (OrchestrationAgentTask, En) => "Do the task the orchestrator assigns you.".into(),
        (OrchestrationDoneWhen, Es) => "Está listo cuando:".into(),
        (OrchestrationDoneWhen, En) => "Done when:".into(),
        (OrchestrationReadDirs(dirs), Es) => format!(
            "Además de tu carpeta de trabajo podés leer estas carpetas, como referencia. No cambies nada en ellas:\n{dirs}"
        ),
        (OrchestrationReadDirs(dirs), En) => {
            format!("Besides your working folder you can read these folders, for reference. Don't change anything in them:\n{dirs}")
        }
        (OrchestrationBuildsOn, Es) => "Resultados de las tareas anteriores de las que depende esta:".into(),
        (OrchestrationBuildsOn, En) => "Results of the earlier tasks this one builds on:".into(),
        (OrchestrationLastAttempt, Es) => "Tu intento anterior de esta tarea falló así:".into(),
        (OrchestrationLastAttempt, En) => "Your previous attempt at this task failed like this:".into(),
        (KanbanWorkAgent(board), Es) => format!("{board} · Trabajo"),
        (KanbanWorkAgent(board), En) => format!("{board} · Work"),
        (KanbanReviewAgent(board), Es) => format!("{board} · Revisión"),
        (KanbanReviewAgent(board), En) => format!("{board} · Review"),
        (KanbanSummaryAgent(board), Es) => format!("{board} · Resumen"),
        (KanbanSummaryAgent(board), En) => format!("{board} · Summary"),
        (KanbanAgentTask, Es) => "Trabajá en la tarea del tablero kanban que te asigne Termo.".into(),
        (KanbanAgentTask, En) => "Work on the kanban task Termo assigns you.".into(),
        (KanbanSuccessCriteria, Es) => "Criterios de éxito:".into(),
        (KanbanSuccessCriteria, En) => "Success criteria:".into(),
        (KanbanTags, Es) => "Etiquetas:".into(),
        (KanbanTags, En) => "Tags:".into(),
        (KanbanOnBranch(branch), Es) => format!("Trabajás en la rama {branch}, en su propia carpeta (git worktree). Commiteá ahí lo que hagas; no cambies de rama."),
        (KanbanOnBranch(branch), En) => format!("You're working on branch {branch}, in its own folder (git worktree). Commit what you do there; don't switch branches."),
        (KanbanWorkHowTo, Es) => "Hacé la tarea hasta cumplir sus criterios de éxito. Anotá las decisiones y los pasos importantes con kanban_log. Al terminar, informá con kanban_finish qué hiciste y si quedó completa; si no pudiste hacerla, usá success \"failed\" y explicá qué te frenó. Después otro agente revisa tu trabajo.".into(),
        (KanbanWorkHowTo, En) => "Do the task until it meets its success criteria. Note decisions and important steps with kanban_log. When you're done, report with kanban_finish what you did and whether it's complete; if you couldn't do it, use success \"failed\" and explain what stopped you. Another agent reviews your work next.".into(),
        (KanbanReviewHowTo, Es) => "Revisá el trabajo hecho para esta tarea (los cambios en la carpeta, por ejemplo con git diff, y lo que informó el agente) contra la tarea y sus criterios de éxito. No arregles vos el código: tu trabajo es juzgarlo. Antes de terminar llamá kanban_review: approve si cumple, o changes con notas concretas de qué cambiar.".into(),
        (KanbanReviewHowTo, En) => "Review the work done for this task (the changes in the folder, with git diff for instance, and what the agent reported) against the task and its success criteria. Don't fix the code yourself: your job is to judge it. Before you end, call kanban_review: approve if it meets them, or changes with concrete notes on what to change.".into(),
        (KanbanSummaryHowTo, Es) => "La tarea está terminada. Escribí para el usuario un resumen de lo que se hizo y qué tan bien cumple sus criterios de éxito, con kanban_finish (full, partial o failed). Mencioná lo que quede pendiente o haya que revisar. No cambies nada.".into(),
        (KanbanSummaryHowTo, En) => "The task is finished. Write the user a summary of what was done and how well it meets its success criteria, with kanban_finish (full, partial or failed). Mention anything left to do or to check. Don't change anything.".into(),
        (KanbanWorkSummary, Es) => "Lo que informó el agente que hizo el trabajo:".into(),
        (KanbanWorkSummary, En) => "What the agent that did the work reported:".into(),
        (KanbanReviewNotes, Es) => "La revisión anterior pidió estos cambios:".into(),
        (KanbanReviewNotes, En) => "The last review asked for these changes:".into(),
        (KanbanUserInstructions, Es) => "Lo que pidió el usuario al destrabar la tarea (tiene prioridad):".into(),
        (KanbanUserInstructions, En) => "What the user asked when they unblocked the task (it comes first):".into(),
        (KanbanDependsOn, Es) => "Resultados de las tareas de las que depende esta:".into(),
        (KanbanDependsOn, En) => "Results of the tasks this one depends on:".into(),
        (KanbanPreviousLog, Es) => "Lo último de la bitácora de la tarea:".into(),
        (KanbanPreviousLog, En) => "The latest entries in the task's log:".into(),
        (KanbanSaveFailed(error), Es) => format!("No se pudo guardar el tablero: {error}"),
        (KanbanSaveFailed(error), En) => format!("Couldn't save the board: {error}"),
        (KanbanNoServer(port), Es) => format!(
            "Los agentes no pueden tomar tareas: el servidor MCP de Termo no está andando, así que no tendrían cómo informar su trabajo ni su veredicto. Lo más probable es que otro Termo abierto esté usando el puerto {port}: cerralo y este tablero sigue solo."
        ),
        (KanbanNoServer(port), En) => format!(
            "The agents can't take tasks: Termo's MCP server isn't running, so they'd have no way to report their work or their verdict. Most likely another open Termo is using port {port}: close it and this board carries on by itself."
        ),
        (KanbanNotFound, Es) => "El tablero ya no existe".into(),
        (KanbanNotFound, En) => "The board no longer exists".into(),
        (KanbanTaskNotFound, Es) => "La tarea ya no existe".into(),
        (KanbanTaskNotFound, En) => "The task no longer exists".into(),
        (KanbanNotARepo, Es) => "El modo con worktrees necesita que la carpeta sea un repositorio de git".into(),
        (KanbanNotARepo, En) => "Worktree mode needs the folder to be a git repository".into(),
        (KanbanNameRequired, Es) => "Poné un nombre al tablero".into(),
        (KanbanNameRequired, En) => "Give the board a name".into(),
        (KanbanBusy, Es) => "Hay tareas en ejecución: esperá a que terminen (o apagá el tablero) para cambiar la carpeta o el modo".into(),
        (KanbanBusy, En) => "Tasks are running: wait for them to end (or switch the board off) to change the folder or the mode".into(),
        (KanbanTitleRequired, Es) => "Poné un título a la tarea".into(),
        (KanbanTitleRequired, En) => "Give the task a title".into(),
        (KanbanNoteRequired, Es) => "Escribí la nota".into(),
        (KanbanNoteRequired, En) => "Write the note".into(),
        (KanbanTooManyTasks, Es) => "El tablero llegó al máximo de tareas".into(),
        (KanbanTooManyTasks, En) => "The board has reached its maximum number of tasks".into(),
        (KanbanTaskRunning, Es) => "Un agente está trabajando en esa tarea".into(),
        (KanbanTaskRunning, En) => "An agent is working on that task".into(),
        (KanbanCancelled, Es) => "La cancelaste mientras un agente trabajaba en ella.".into(),
        (KanbanCancelled, En) => "You cancelled it while an agent was working on it.".into(),
        (KanbanRunFailed(why), Es) => format!("El agente no pudo terminarla: {why}"),
        (KanbanRunFailed(why), En) => format!("The agent couldn't finish it: {why}"),
        (KanbanTooManyRounds(times), Es) => format!("La revisión la devolvió {times} veces. Mirá las notas y decidí cómo seguir."),
        (KanbanTooManyRounds(times), En) => format!("Review sent it back {times} times. Look at the notes and decide how to go on."),
        (KanbanNoVerdict, Es) => "El agente de revisión terminó sin aprobarla ni pedir cambios.".into(),
        (KanbanNoVerdict, En) => "The review agent ended without approving it or asking for changes.".into(),
        (KanbanWorktreeFailed(error), Es) => format!("No se pudo crear el worktree de la tarea: {error}"),
        (KanbanWorktreeFailed(error), En) => format!("Couldn't create the task's worktree: {error}"),
        (KanbanNotMergeable, Es) => "Esa tarea no tiene una rama terminada para mergear".into(),
        (KanbanNotMergeable, En) => "That task has no finished branch to merge".into(),
        (KanbanBadBranch, Es) => "Ese nombre de rama no es válido: no puede empezar con «-» ni tener espacios".into(),
        (KanbanBadBranch, En) => "That isn't a valid branch name: it can't start with \"-\" or have spaces".into(),
        (KanbanMergeFailed(error), Es) => format!("No se pudo mergear (la carpeta quedó como estaba): {error}"),
        (KanbanMergeFailed(error), En) => format!("Couldn't merge (the folder was left as it was): {error}"),
        (AiModeOff, Es) => "Modo IA está apagado: activalo en Preferencias para usar los agentes".into(),
        (AiModeOff, En) => "AI Mode is off: turn it on in Preferences to use agents".into(),
        (AskFolderRunsPrograms, Es) => {
            "La configuración del repositorio de esta carpeta nombra programas que git ejecutaría al mirarla (filtros o drivers de diff), así que Termo no deja que un agente la mire por su cuenta".into()
        }
        (AskFolderRunsPrograms, En) => {
            "The config of this folder's repository names programs git would run to look at it (filters or diff drivers), so Termo doesn't let an agent look at it on its own".into()
        }

        (AgentConnectorBadName(name), En) => format!("\"{name}\" can't be a name: use letters, digits and _ (or - in a header)"),

        (GitNotFound, Es) => "No se encontró git en esta computadora".into(),
        (GitNotFound, En) => "git wasn't found on this computer".into(),
        (GitNotARepo, Es) => "Esa carpeta no es un repositorio de git".into(),
        (GitNotARepo, En) => "That folder isn't a git repository".into(),

        (HarnessInvalid(file, error), Es) => format!("No se pudo leer {file}: {error}"),
        (HarnessInvalid(file, error), En) => format!("Couldn't read {file}: {error}"),
        (HarnessWriteFailed(error), Es) => format!("No se pudieron escribir los archivos del harness: {error}"),
        (HarnessWriteFailed(error), En) => format!("Couldn't write the harness files: {error}"),
        (HarnessAssistBusy, Es) => "Ya hay un agente trabajando en el harness de este repositorio".into(),
        (HarnessAssistBusy, En) => "An agent is already working on this repository's harness".into(),
        (HarnessAssistCancelled, Es) => "Cancelado".into(),
        (HarnessAssistCancelled, En) => "Cancelled".into(),
        (HarnessAssistTimedOut, Es) => "El agente tardó demasiado y se lo detuvo".into(),
        (HarnessAssistTimedOut, En) => "The agent took too long and was stopped".into(),
        (HarnessAssistFailed(error), Es) => format!("El agente no pudo responder: {error}"),
        (HarnessAssistFailed(error), En) => format!("The agent couldn't answer: {error}"),
        (HarnessFileTooLong(file), Es) => format!("{file} es demasiado largo para unificarlo"),
        (HarnessFileTooLong(file), En) => format!("{file} is too long to unify"),
        (HarnessNothingToUnify, Es) => "Hace falta tener al menos dos archivos de instrucciones con texto para unificar".into(),
        (HarnessNothingToUnify, En) => "Unifying needs at least two instruction files with text in them".into(),
        (HarnessNotAnInstructionFile(file), Es) => format!("{file} no es un archivo de instrucciones"),
        (HarnessNotAnInstructionFile(file), En) => format!("{file} isn't an instruction file"),
        (HarnessChangedMeanwhile(file), Es) => format!("{file} cambió mientras tanto: volvé a unificar"),
        (HarnessChangedMeanwhile(file), En) => format!("{file} changed in the meantime: unify again"),
        (GitBusy, Es) => "Ya hay una acción de git en curso en este repositorio".into(),
        (GitBusy, En) => "A git action is already running on this repository".into(),
        (GitFailed(error), Es) => format!("Git no pudo hacerlo: {error}"),
        (GitFailed(error), En) => format!("Git couldn't do it: {error}"),
        (GitTimedOut, Es) => "Git tardó demasiado y se canceló. Revisá la conexión y probá de nuevo.".into(),
        (GitTimedOut, En) => "Git took too long and was cancelled. Check the connection and try again.".into(),
        (GitNeedsCredentials(said), Es) => {
            format!("Git necesita que te identifiques y acá no tiene dónde preguntar. Corré el comando una vez en la consola para guardar las credenciales.\n{said}")
        }
        (GitNeedsCredentials(said), En) => {
            format!("Git needs you to sign in and has nowhere to ask here. Run the command once in the console to save the credentials.\n{said}")
        }
        (GitCancelled, Es) => "Cancelado".into(),
        (GitCancelled, En) => "Cancelled".into(),
        (GitBranchNameInvalid(name), Es) => format!("\"{name}\" no sirve como nombre de rama"),
        (GitBranchNameInvalid(name), En) => format!("\"{name}\" can't be a branch's name"),
        (GitNoUpstream, Es) => "Esta rama todavía no está en el remoto: publicala primero".into(),
        (GitNoUpstream, En) => "This branch isn't on the remote yet: publish it first".into(),
        (GitNoRemote, Es) => "El repositorio no tiene ningún remoto configurado".into(),
        (GitNoRemote, En) => "The repository has no remote set up".into(),
        (GitDetached, Es) => "No estás en ninguna rama (HEAD suelto): cambiá a una rama primero".into(),
        (GitDetached, En) => "You aren't on a branch (detached HEAD): switch to one first".into(),
        (GitCommitNeedsMessage, Es) => "Escribí un mensaje para el commit".into(),
        (GitCommitNeedsMessage, En) => "Write a message for the commit".into(),
        (WorktreeMainOnOtherBranch(current, base), Es) => {
            format!("La carpeta principal está en «{current}», no en «{base}»: cambiala a «{base}» para mergear")
        }
        (WorktreeMainOnOtherBranch(current, base), En) => {
            format!("The main folder is on \"{current}\", not \"{base}\": switch it to \"{base}\" to merge")
        }
        (WorktreeNeedsName, Es) => "Poné un nombre para la tarea (letras o números)".into(),
        (WorktreeNeedsName, En) => "Give the task a name (letters or numbers)".into(),
        (WorktreeNotFound, Es) => "Ese worktree ya no está".into(),
        (WorktreeNotFound, En) => "That worktree is gone".into(),
        (WorktreeNothingToMerge, Es) => "No hay commits para mergear: commiteá los cambios primero".into(),
        (WorktreeNothingToMerge, En) => "There are no commits to merge: commit the changes first".into(),
        (PrCliMissing(cli), Es) => format!("Hace falta tener instalado «{cli}»"),
        (PrCliMissing(cli), En) => format!("\"{cli}\" needs to be installed"),
        (PrNotSignedIn(cli), Es) => format!("Iniciá sesión con «{cli} auth login» en una consola"),
        (PrNotSignedIn(cli), En) => format!("Sign in with \"{cli} auth login\" in a console"),
        (PrUnreadable(cli), Es) => format!("No se entendió lo que respondió «{cli}»"),
        (PrUnreadable(cli), En) => format!("Couldn't make sense of what \"{cli}\" answered"),
        (PrFailed(error), Es) => format!("No se pudo: {error}"),
        (PrFailed(error), En) => format!("It couldn't be done: {error}"),
        (PrUnsupported, Es) => "Acá no hay cómo consultar los pull requests de este servicio".into(),
        (PrUnsupported, En) => "There's no way here to ask this service for its pull requests".into(),
        (PrNeedsTitle, Es) => "Ponele un título".into(),
        (PrNeedsTitle, En) => "Give it a title".into(),
        (GitReviewBusy, Es) => "Ya hay una revisión en curso en este repositorio".into(),
        (GitReviewBusy, En) => "There's already a review under way in this repository".into(),
        (GitReviewFailed(error), Es) => format!("La revisión no se pudo hacer: {error}"),
        (GitReviewFailed(error), En) => format!("The review couldn't be done: {error}"),
        (GitReviewNothing, Es) => "No hay cambios para revisar".into(),
        (GitReviewNothing, En) => "There are no changes to review".into(),
        (GitReviewCancelled, Es) => "Revisión cancelada".into(),
        (GitReviewCancelled, En) => "Review cancelled".into(),
        (GitReviewTimedOut, Es) => "La revisión tardó más de lo permitido. Se puede subir el tiempo en Preferencias → Git".into(),
        (GitReviewTimedOut, En) => "The review took longer than allowed. The time can be raised in Preferences → Git".into(),
        (GitReviewUnavailable, Es) => {
            "La configuración de este repositorio nombra programas que git ejecutaría al mirar los cambios (filtros o drivers de diff), así que Termo no lo hace revisar".into()
        }
        (GitReviewUnavailable, En) => {
            "This repository's config names programs git would run to look at changes (filters or diff drivers), so Termo doesn't have it reviewed".into()
        }
        (GitReviewNoBase, Es) => "No se encontró una rama base contra la cual revisar".into(),
        (GitReviewNoBase, En) => "No base branch was found to review against".into(),
        (GitReviewGone, Es) => "Esa revisión ya no está".into(),
        (GitReviewGone, En) => "That review is no longer there".into(),
        (GitReviewFixNeedsEdit, Es) => "Ese agente solo puede mirar: para arreglar hace falta uno que pueda cambiar archivos".into(),
        (GitReviewFixNeedsEdit, En) => "That agent can only look: fixing takes one that can change files".into(),
        (GitReviewAgentGone, Es) => "El agente elegido para arreglar ya no está, o dejó de ser un arreglador. Elegí otro en Preferencias → Git".into(),
        (GitReviewAgentGone, En) => "The agent picked to fix is gone, or isn't a fixer any more. Pick another in Preferences → Git".into(),
        (GitReviewNoPr, Es) => "Esta rama no tiene un pull request abierto".into(),
        (GitReviewNoPr, En) => "This branch has no open pull request".into(),
        (GitReviewCommentTitle, Es) => "Revisión de código (Termo)".into(),
        (GitReviewCommentTitle, En) => "Code review (Termo)".into(),
        (GitReviewSerious, Es) => "Grave".into(),
        (GitReviewSerious, En) => "Serious".into(),
        (GitReviewWarning, Es) => "Aviso".into(),
        (GitReviewWarning, En) => "Warning".into(),
        (GitReviewSuggestion, Es) => "Sugerencia".into(),
        (GitReviewSuggestion, En) => "Suggestion".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_messages() -> Vec<Msg<'static>> {
        vec![
            Msg::PreferencesTitle,
            Msg::HomeDirNotFound,
            Msg::NotAJsonObject("settings.json"),
            Msg::HooksNotAnObject,
            Msg::HooksEventNotAList("Stop"),
            Msg::OhMyPoshNoBinary,
            Msg::StarshipNoBinary,
            Msg::StarshipNotInstalled,
            Msg::InvalidThemeName("x"),
            Msg::FontFileNotFound("Fira Code"),
            Msg::ClaudeCliNotFound,
            Msg::CodexCliNotFound,
            Msg::GeminiCliNotFound,
            Msg::CopilotCliNotFound,
            Msg::GrokCliNotFound,
            Msg::OpenCodeCliNotFound,
            Msg::AntigravityCliNotFound,
            Msg::OpenCodeJsoncConfig("x"),
            Msg::HookFileNotOurs("x"),
            Msg::LocalOllamaError("x"),
            Msg::LocalOllamaUnreachable("x"),
            Msg::LocalBadModelName("x"),
            Msg::LocalPullCancelled,
            Msg::LocalPullIncomplete,
            Msg::LocalOllamaNotInstalled,
            Msg::LocalOllamaStartFailed("x"),
            Msg::LocalOllamaNoAnswer,
            Msg::LocalInstallBusy,
            Msg::LocalInstallLinux,
            Msg::LocalInstallCancelled,
            Msg::LocalInstallFailed("x"),
            Msg::LocalMoveBusy,
            Msg::LocalRemoteHost,
            Msg::LocalRemoteStop,
            Msg::LocalNotEnoughSpace("1 GB", "0.5 GB"),
            Msg::LocalMoveFailed("x"),
            Msg::LocalMoveLostModels("x"),
            Msg::LocalMoveCancelled,
            Msg::LocalMoveCorrupt("x"),
            Msg::LocalAgentsBusy,
            Msg::LocalModelNote,
            Msg::NpmNotFound,
            Msg::AgentInstallBusy,
            Msg::AgentInstallCancelled,
            Msg::AgentInstallBadFolder("x"),
            Msg::AgentInstallFailed("x"),
            Msg::AgentInstallNoPermission("x"),
            Msg::AgentInstalledNotFound("grok"),
            Msg::MarketplaceCommandFailed("exit 1"),
            Msg::InvalidComponentName("../x"),
            Msg::CodexHasNoPlugins,
            Msg::McpRegistryUnreachable("timeout"),
            Msg::McpCodexHeadersUnsupported,
            Msg::McpNameTaken("github", "claude"),
            Msg::SourceKeyMissing,
            Msg::SourceKeyInvalid,
            Msg::SourceNeedsNoKey,
            Msg::SourceKeyNotSaved("locked"),
            Msg::SmitheryKeyRejected,
            Msg::SmitheryNotFound,
            Msg::SmitheryRateLimited,
            Msg::SmitheryUnreachable("timeout"),
            Msg::UnsafeMcpLaunchValue("-c"),
            Msg::UnsafeMcpRemoteUrl("file:///etc/passwd"),
            Msg::FolderUnreadable("C:\\x", "access denied"),
            Msg::FolderNameInvalid("a/b"),
            Msg::FolderExists("project"),
            Msg::FolderCreateFailed("project", "access denied"),
            Msg::FileReadFailed("a.txt", "access denied"),
            Msg::FileTooLarge("big.log", 5),
            Msg::FileNotText("image.png"),
            Msg::FileWriteFailed("a.txt", "access denied"),
            Msg::AgentTaskMissing,
            Msg::AgentAlreadyRunning,
            Msg::AgentWorkDirMissing("C:\\x"),
            Msg::AgentRunFailed("not found"),
            Msg::AgentSaveFailed("disk full"),
            Msg::AgentStopped,
            Msg::AgentTimedOut(15),
            Msg::AgentNotifySuccess("A"),
            Msg::AgentNotifyFailed("A"),
            Msg::AgentNotifyQuestion("A"),
            Msg::OrchestrationNotifyQuestion("A", "O"),
            Msg::OrchestrationNotifyDone("O"),
            Msg::OrchestrationNotifyAwaitingApproval("O"),
            Msg::OrchestrationNotifyPaused("O"),
            Msg::OrchestrationNotifyFailed("O"),
            Msg::AgentsHostDown,
            Msg::AgentsHostBusy,
            Msg::AgentsHostStartFailed("x"),
            Msg::AgentExitedWith("1"),
            Msg::AgentSecretFailed("locked"),
            Msg::AgentDraftFailed("timeout"),
            Msg::AgentGithubNeedsRepo,
            Msg::AgentGithubClaudeOnly,
            Msg::AgentGithubWriteFailed("access denied"),
            Msg::AgentConnectorIncomplete,
            Msg::AgentConnectorBadName("MY VAR"),
            Msg::AgentImportNotAgent,
            Msg::AgentGitNotRepo("C:\\x"),
            Msg::AgentHookFailed("access denied"),
            Msg::AgentImportTooNew,
            Msg::AgentFileFailed("a.json", "access denied"),
            Msg::AgentBadConnectorName("x,Bash"),
            Msg::AgentBadVariable("NODE_OPTIONS"),
            Msg::AgentBadModel("--x"),
            Msg::AgentImportRejected("Revisor", "bad name"),
            Msg::AgentLaunchUnsafePath(r"C:\a&b\codex.cmd"),
            Msg::AgentFavoriteInvalid,
            Msg::ProjectDailyLimit(20),
            Msg::ProjectNotFound,
            Msg::TeamStepPlan,
            Msg::TeamStepWork,
            Msg::TeamStepSynthesize,
            Msg::TeamStepReview,
            Msg::TeamStepArgue,
            Msg::TeamStepJudge,
            Msg::TeamStepVote,
            Msg::TeamStepPropose,
            Msg::TeamStepTally,
            Msg::TeamStepSlice,
            Msg::TeamStepVerify,
            Msg::TeamSecurity,
            Msg::TeamFix,
            Msg::TeamLesson,
            Msg::TeamUnavailable,
            Msg::AgentReadFolder("docs"),
            Msg::AgentFolderAllowed,
            Msg::AgentFolderDenied,
            Msg::TeamMessageInvalid,
            Msg::ProjectNoEntry,
            Msg::ProjectDraftFailed("timeout"),
            Msg::ProjectImproveFailed("timeout"),
            Msg::ProjectImportNotProject,
            Msg::ProjectVersionMissing,
            Msg::KeepAwakeFailed("access denied"),
            Msg::KeepAwakeReason,
            Msg::AiModeOff,
            Msg::AskFolderRunsPrograms,
            Msg::OrchestrationPlanFailed("timeout"),
            Msg::OrchestrationReportFailed("timeout"),
            Msg::OrchestrationCanAsk,
            Msg::OrchestrationAskWhenUnsure,
            Msg::OrchestrationNoAsking,
            Msg::OrchestrationClarifications,
            Msg::OrchestrationQuestionClosed,
            Msg::OrchestrationServiceBlocked("Anthropic", "m", "403"),
            Msg::OrchestrationNoFolder("/x"),
            Msg::OrchestrationFolderRequired,
            Msg::OrchestrationNotFound,
            Msg::OrchestrationWrongState,
            Msg::OrchestrationEmptyPlan,
            Msg::OrchestrationSaveFailed("x"),
            Msg::OrchestrationStopped,
            Msg::OrchestrationInterrupted,
            Msg::OrchestrationOverBudget("$2.00", "$1.00"),
            Msg::OrchestrationBlocked,
            Msg::OrchestrationNoReview("timeout"),
            Msg::OrchestrationAgentTask,
            Msg::OrchestrationDoneWhen,
            Msg::OrchestrationReadDirs("- /x"),
            Msg::OrchestrationBuildsOn,
            Msg::OrchestrationLastAttempt,
            Msg::GitNotFound,
            Msg::GitNotARepo,
            Msg::KanbanWorkAgent("b"),
            Msg::KanbanReviewAgent("b"),
            Msg::KanbanSummaryAgent("b"),
            Msg::KanbanAgentTask,
            Msg::KanbanSuccessCriteria,
            Msg::KanbanTags,
            Msg::KanbanOnBranch("x"),
            Msg::KanbanWorkHowTo,
            Msg::KanbanReviewHowTo,
            Msg::KanbanSummaryHowTo,
            Msg::KanbanWorkSummary,
            Msg::KanbanReviewNotes,
            Msg::KanbanUserInstructions,
            Msg::KanbanDependsOn,
            Msg::KanbanPreviousLog,
            Msg::KanbanSaveFailed("x"),
            Msg::KanbanNoServer(1),
            Msg::KanbanNotFound,
            Msg::KanbanTaskNotFound,
            Msg::KanbanNotARepo,
            Msg::KanbanNameRequired,
            Msg::KanbanBusy,
            Msg::KanbanTitleRequired,
            Msg::KanbanNoteRequired,
            Msg::KanbanTooManyTasks,
            Msg::KanbanTaskRunning,
            Msg::KanbanCancelled,
            Msg::KanbanRunFailed("x"),
            Msg::KanbanTooManyRounds("3"),
            Msg::KanbanNoVerdict,
            Msg::KanbanWorktreeFailed("x"),
            Msg::KanbanNotMergeable,
            Msg::KanbanBadBranch,
            Msg::KanbanMergeFailed("x"),
            Msg::HarnessInvalid(".termo/harness.json", "x"),
            Msg::HarnessWriteFailed("x"),
            Msg::HarnessAssistBusy,
            Msg::HarnessAssistCancelled,
            Msg::HarnessAssistTimedOut,
            Msg::HarnessAssistFailed("x"),
            Msg::HarnessFileTooLong("CLAUDE.md"),
            Msg::HarnessNothingToUnify,
            Msg::HarnessNotAnInstructionFile("x"),
            Msg::HarnessChangedMeanwhile("CLAUDE.md"),
            Msg::GitBusy,
            Msg::GitFailed("exit 1"),
            Msg::GitTimedOut,
            Msg::GitNeedsCredentials("terminal prompts disabled"),
            Msg::GitCancelled,
            Msg::GitBranchNameInvalid("-x"),
            Msg::GitNoUpstream,
            Msg::GitNoRemote,
            Msg::GitDetached,
            Msg::GitCommitNeedsMessage,
            Msg::WorktreeMainOnOtherBranch("a", "b"),
            Msg::WorktreeNeedsName,
            Msg::WorktreeNotFound,
            Msg::WorktreeNothingToMerge,
            Msg::PrCliMissing("gh"),
            Msg::PrNotSignedIn("gh"),
            Msg::PrUnreadable("gh"),
            Msg::PrFailed("x"),
            Msg::PrUnsupported,
            Msg::PrNeedsTitle,
            Msg::GitReviewBusy,
            Msg::GitReviewFailed("x"),
            Msg::GitReviewNothing,
            Msg::GitReviewCancelled,
            Msg::GitReviewTimedOut,
            Msg::GitReviewUnavailable,
            Msg::GitReviewNoBase,
            Msg::GitReviewGone,
            Msg::GitReviewFixNeedsEdit,
            Msg::GitReviewAgentGone,
            Msg::GitReviewNoPr,
            Msg::GitReviewCommentTitle,
            Msg::GitReviewSerious,
            Msg::GitReviewWarning,
            Msg::GitReviewSuggestion,
        ]
    }

    #[test]
    fn every_message_renders_in_both_languages() {
        for lang in [Lang::Es, Lang::En] {
            for msg in all_messages() {
                assert!(!tr_in(lang, msg).trim().is_empty());
            }
        }
    }

    #[test]
    fn languages_differ_and_params_are_included() {
        assert_ne!(tr_in(Lang::Es, Msg::PreferencesTitle), tr_in(Lang::En, Msg::PreferencesTitle));
        assert!(tr_in(Lang::En, Msg::InvalidThemeName("dracula")).contains("dracula"));
    }
}
