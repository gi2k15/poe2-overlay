// Espelha o GuideView/Snapshot do Rust (serde camelCase).
export interface Step {
  text: string;
  optional: boolean;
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
}
