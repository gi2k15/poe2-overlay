// Espelha o GuideView/Snapshot do Rust (serde camelCase).
export interface Step {
  text: string;
  optional: boolean;
  reward: string | null;
  done: boolean;
}

export interface GuideView {
  zoneName: string;
  act: number;
  stepIndex: number;
  stepCount: number;
  areaLevel: number | null;
  charLevel: number | null;
  character: string | null;
  characters: string[];
  offRoute: string | null;
  steps: Step[];
  tips: string[];
  sourcesLabel: string;
  hotkeyHint: string;
  notice: string | null;
}

export interface Appearance {
  opacity: number;
  fontSize: number;
  fontFamily: string;
}

export interface Snapshot {
  view: GuideView;
  appearance: Appearance;
  editMode: boolean;
  visible: boolean;
}

export interface Cursor {
  visit: number;
  step: number;
}

export interface FullVisit {
  index: number;
  zoneName: string;
  areaLevel: number | null;
  steps: Step[];
  tips: string[];
}

export interface FullAct {
  act: number;
  visits: FullVisit[];
}

export interface FullGuide {
  acts: FullAct[];
  cursor: Cursor;
  character: string | null;
  hotkeyHint: string;
  update: 'none' | 'available' | 'applying' | 'failed';
}

/** O que o clique num passo pede (`ClickMode` no Rust). */
export type ClickMode = 'go' | 'done' | 'doneUpTo';

/** `MapPayload` do Rust (map_images.rs). */
export interface MapPayload {
  revision: number;
  visible: boolean;
  editMode: boolean;
  opacity: number;
  index: number;
  count: number;
  hotkey: string;
  credit: string;
  outdated: boolean;
  status: 'empty' | 'loading' | 'ready' | 'unavailable';
  imagePath: string | null;
}
