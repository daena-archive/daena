import { localizeUi } from "./i18n/ui.ts";
type PendingConfirm = {
  kind: "confirm";
  title: string;
  message: string;
  confirmLabel: string;
  danger: boolean;
  cancelLabel: string;
  resolve: (value: boolean) => void;
};

type PendingPrompt = {
  kind: "prompt";
  title: string;
  message: string;
  value: string;
  placeholder: string;
  confirmLabel: string;
  resolve: (value: string | null) => void;
};

type PendingSave = {
  kind: "save";
  title: string;
  message: string;
  confirmLabel: string;
  resolve: (value: "save" | "discard" | null) => void;
};

type DraftOptions = {
  title: string;
  message: string;
  discardLabel: string;
  saveLabel?: string;
};

type PendingDraft = DraftOptions & { kind: "draft"; resolve: PendingSave["resolve"] };
type PendingRecent = {
  kind: "recent";
  title: string;
  message: string;
  resolve: (value: "locate" | "remove" | null) => void;
};
type PendingDialog = PendingConfirm | PendingPrompt | PendingSave | PendingDraft | PendingRecent;

export function recentProjectDialog(title: string, message: string): Promise<"locate" | "remove" | null> {
  return new Promise((resolve) => enqueue({ kind: "recent", title, message, resolve }));
}

export function draftLeaveDialog(options: DraftOptions): Promise<"save" | "discard" | null> {
  return new Promise((resolve) => enqueue({ kind: "draft", ...options, resolve }));
}

export function saveDiscardDialog(title: string, message: string): Promise<"save" | "discard" | null> {
  return new Promise((resolve) => enqueue({ kind: "save", title, message, confirmLabel: localizeUi("Save"), resolve }));
}

type DialogState = {
  open: boolean;
  current: PendingDialog | null;
  queue: PendingDialog[];
};

export const dialogState: DialogState = $state({
  open: false,
  current: null,
  queue: [],
});

type ConfirmOptions = {
  title: string;
  message: string;
  confirmLabel?: string;
  danger?: boolean;
  cancelLabel?: string;
};

type PromptOptions = {
  title: string;
  message: string;
  value?: string;
  placeholder?: string;
  confirmLabel?: string;
};

/**
 * Native-safe confirm. window.confirm is a silent no-op on macOS Tauri/WKWebView,
 * so every caller must go through this service rendered by <DialogHost />.
 */
export function confirmDialog(options: ConfirmOptions): Promise<boolean> {
  return new Promise<boolean>((resolve) => {
    const request: PendingConfirm = {
      kind: "confirm",
      title: options.title,
      message: options.message,
      confirmLabel: options.confirmLabel ?? localizeUi("Confirm"),
      danger: options.danger ?? false,
      cancelLabel: options.cancelLabel ?? localizeUi("Cancel"),
      resolve,
    };
    enqueue(request);
  });
}

/**
 * Native-safe text prompt. Returns the trimmed value on confirm, or null on
 * cancel. Empty input counts as a confirmed empty string.
 */
export function promptDialog(options: PromptOptions): Promise<string | null> {
  return new Promise<string | null>((resolve) => {
    const request: PendingPrompt = {
      kind: "prompt",
      title: options.title,
      message: options.message,
      value: options.value ?? "",
      placeholder: options.placeholder ?? "",
      confirmLabel: options.confirmLabel ?? localizeUi("OK"),
      resolve,
    };
    enqueue(request);
  });
}

function enqueue(request: PendingDialog) {
  if (dialogState.open) {
    dialogState.queue.push(request);
    return;
  }
  dialogState.open = true;
  dialogState.current = request;
}

export function resolveDialog(value: boolean | string | null) {
  const { current } = dialogState;
  if (current) current.resolve(value as never);
  dialogState.current = null;
  const next = dialogState.queue.shift();
  if (next) {
    dialogState.current = next;
    return;
  }
  dialogState.open = false;
}
