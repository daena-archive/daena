export type FrameTarget = { mapEntityId: string; linkId?: string; featureId?: string };
export type NativeVectorSessionApi = {
  hasFrame?: (mapId: string) => boolean;
  focusFrame?: (target: FrameTarget) => Promise<void>;
  refreshFrame?: (mapId: string) => void;
  frameBusy?: (mapId: string) => boolean;
  save: () => Promise<void>;
  refreshPins?: () => Promise<void>;
  preparePick?: () => Promise<boolean>;
  pendingTask?: () => string | null;
  saving?: () => boolean;
  changes?: () => string;
  isDirty: () => boolean;
  /** Identities of drafts reviewed by a leave prompt, including edits to an already dirty map. */
  closeState?: () => readonly unknown[];
  teardown: () => void;
};

/** Each location owns a slot. A late unmount can only release its own registration. */
export class NativeVectorSession {
  current: NativeVectorSessionApi | null = null;
  // Only the first editor opened after creation inherits the inspected location.
  previewLocation: { mapId: string; point: [number, number] } | null = null;

  takePreviewLocation(mapId: string) {
    const location = this.previewLocation;
    this.previewLocation = null;
    return location?.mapId === mapId ? location.point : null;
  }

  registerNativeVectorSession(api: NativeVectorSessionApi) {
    this.current = api;
    return () => {
      if (this.current === api) this.current = null;
    };
  }
}
