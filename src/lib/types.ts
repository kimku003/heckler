export type Category = "dev" | "finance" | "motivation" | "wellness";

export interface QuietHours {
  enabled: boolean;
  start: string;
  end: string;
}

export interface Settings {
  minMinutes: number;
  maxMinutes: number;
  categories: Category[];
  maxIntensity: number;
  language: string;
  quietHours: QuietHours;
  paused: boolean;
  snoozeUntil: string | null;
  autostart: boolean;
  showWelcome: boolean;
}

export interface Status {
  paused: boolean;
  snoozeUntil: string | null;
  nextFireAt: string | null;
  bankSize: number;
}

export interface Message {
  id: string;
  text: string;
  category: Category;
  intensity: number;
  lang: string;
}
