import { localizeUi } from "../i18n/ui.ts";
import type { AiStreamEvent } from "$lib/project/client";

export interface TextGenerationStreamState {
  streamText: string;
  proposal: string;
  progressMessage: string;
}

function fullerOutput(streamText: string, terminalOutput: string | null): string {
  if (terminalOutput === null) return streamText;
  return terminalOutput.length >= streamText.length ? terminalOutput : streamText;
}

export function reduceTextGenerationEvent(
  state: TextGenerationStreamState,
  event: AiStreamEvent,
): TextGenerationStreamState {
  if (event.phase === "started") return { ...state, progressMessage: localizeUi("Preparing model…") };
  if (event.phase === "reasoning") return { ...state, progressMessage: localizeUi("Model is thinking…") };
  if (event.phase === "delta" && event.delta) {
    return {
      ...state,
      streamText: state.streamText + event.delta,
      progressMessage: localizeUi("Writing proposal…"),
    };
  }
  if (event.phase === "cancelled" || event.phase === "failed") {
    return { streamText: "", proposal: "", progressMessage: "" };
  }
  if (event.phase === "completed" || event.phase === "deadline_exceeded") {
    const proposal = fullerOutput(state.streamText, event.output);
    return {
      streamText: state.streamText,
      proposal: proposal || state.proposal,
      progressMessage: "",
    };
  }
  return state;
}
