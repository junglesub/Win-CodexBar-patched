import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { SettingsSnapshot } from "../types/bridge";
import FloatBarSettingsSection from "./SettingsSection";

vi.mock("../hooks/useLocale", () => ({
  useLocale: () => ({ t: (key: string) => key }),
}));

function settings(overrides: Partial<SettingsSnapshot> = {}): SettingsSnapshot {
  return {
    floatBarEnabled: true,
    floatBarOpacity: 90,
    floatBarBackgroundColor: "#FFFFFF",
    floatBarBackgroundOpacity: 8,
    floatBarScale: 100,
    floatBarOrientation: "horizontal",
    floatBarStyle: "floating",
    floatBarShowCost: false,
    claudeDailyRoutinesUsageVisible: true,
    alibabaTokenPlanRegion: "cn",
    weeklyProgressWorkDays: null,
    floatBarShowResetInline: false,
    floatBarHidePercentWhenExhausted: false,
    floatBarExhaustedClockTime: false,
    floatBarExhaustedWeekdayTime: false,
    floatBarDarkText: false,
    floatBarClickThrough: false,
    floatBarBatteryStyle: false,
    floatBarBatterySlots: [],
    floatBarShowRemaining: false,
    ...overrides,
  } as SettingsSnapshot;
}

describe("FloatBar settings", () => {
  it("renders one cost toggle", () => {
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={vi.fn()} />,
    );

    expect(screen.getAllByText("FloatBarShowCost")).toHaveLength(1);
  });

  it("renders the hide-percent-when-exhausted toggle", () => {
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={vi.fn()} />,
    );

    expect(screen.getAllByText("FloatBarHidePercentWhenExhausted")).toHaveLength(1);
  });

  it("disables the clock-style toggle while hide-percent is off", () => {
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={vi.fn()} />,
    );

    expect(screen.getByLabelText("FloatBarExhaustedClockTime")).toBeDisabled();
  });

  it("disables the weekday toggle until clock style is on", () => {
    render(
      <FloatBarSettingsSection
        settings={settings({ floatBarHidePercentWhenExhausted: true })}
        saving={false}
        set={vi.fn()}
      />,
    );

    expect(screen.getByLabelText("FloatBarExhaustedWeekdayTime")).toBeDisabled();
  });

  it("persists the pace text color toggle", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={set} />,
    );

    expect(screen.getByLabelText("FloatBarPaceTextColorLabel")).toBeEnabled();
    fireEvent.click(screen.getByLabelText("FloatBarPaceTextColorLabel"));
    expect(set).toHaveBeenCalledWith({ floatBarPaceTextColor: true });
  });

  it("persists the pace time delta toggle", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={set} />,
    );

    expect(screen.getByLabelText("FloatBarPaceTimeDeltaLabel")).toBeEnabled();
    fireEvent.click(screen.getByLabelText("FloatBarPaceTimeDeltaLabel"));
    expect(set).toHaveBeenCalledWith({ floatBarPaceTimeDelta: true });
  });

  it("persists the weekday toggle once clock style is on", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection
        settings={settings({
          floatBarHidePercentWhenExhausted: true,
          floatBarExhaustedClockTime: true,
        })}
        saving={false}
        set={set}
      />,
    );

    expect(screen.getByLabelText("FloatBarExhaustedWeekdayTime")).toBeEnabled();
    fireEvent.click(screen.getByLabelText("FloatBarExhaustedWeekdayTime"));
    expect(set).toHaveBeenCalledWith({ floatBarExhaustedWeekdayTime: true });
  });

  it("persists the clock-style toggle once hide-percent is on", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection
        settings={settings({ floatBarHidePercentWhenExhausted: true })}
        saving={false}
        set={set}
      />,
    );

    expect(screen.getByLabelText("FloatBarExhaustedClockTime")).toBeEnabled();
    fireEvent.click(screen.getByLabelText("FloatBarExhaustedClockTime"));
    expect(set).toHaveBeenCalledWith({ floatBarExhaustedClockTime: true });
  });

  it("sends an uppercased color patch on change", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={set} />,
    );

    fireEvent.change(screen.getByLabelText("FloatBarBackgroundColor"), {
      target: { value: "#12abef" },
    });

    expect(set).toHaveBeenCalledWith({ floatBarBackgroundColor: "#12ABEF" });
  });

  it("defers the background opacity save until pointer up", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={set} />,
    );

    const range = screen.getByLabelText("FloatBarBackgroundOpacity");
    fireEvent.change(range, { target: { value: "37" } });

    // Draft-only during `change`; no save yet.
    expect(set).not.toHaveBeenCalled();

    fireEvent.pointerUp(range);
    expect(set).toHaveBeenCalledWith({ floatBarBackgroundOpacity: 37 });
  });

  it("resets both background values in a single patch", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection
        settings={settings({
          floatBarBackgroundColor: "#12ABEF",
          floatBarBackgroundOpacity: 37,
        })}
        saving={false}
        set={set}
      />,
    );

    fireEvent.click(screen.getByText("FloatBarResetBackground"));

    expect(set).toHaveBeenCalledTimes(1);
    expect(set).toHaveBeenCalledWith({
      floatBarBackgroundColor: "#FFFFFF",
      floatBarBackgroundOpacity: 8,
    });
  });

  it("disables the background controls while saving", () => {
    render(
      <FloatBarSettingsSection settings={settings()} saving set={vi.fn()} />,
    );

    expect(screen.getByLabelText("FloatBarBackgroundColor")).toBeDisabled();
    expect(screen.getByLabelText("FloatBarBackgroundOpacity")).toBeDisabled();
    expect(screen.getByText("FloatBarResetBackground")).toBeDisabled();
  });

  it("disables the background controls when the float bar is off", () => {
    render(
      <FloatBarSettingsSection
        settings={settings({ floatBarEnabled: false })}
        saving={false}
        set={vi.fn()}
      />,
    );

    expect(screen.getByLabelText("FloatBarBackgroundColor")).toBeDisabled();
    expect(screen.getByLabelText("FloatBarBackgroundOpacity")).toBeDisabled();
    expect(screen.getByText("FloatBarResetBackground")).toBeDisabled();
  });

  it("disables reset when the values already equal the defaults", () => {
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={vi.fn()} />,
    );

    expect(screen.getByText("FloatBarResetBackground")).toBeDisabled();
  });

  it("renders and toggles the battery-style setting", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={set} />,
    );

    const toggle = screen.getByLabelText("FloatBarBatteryStyleLabel");
    expect(toggle).toBeEnabled();
    expect(toggle).not.toBeChecked();

    fireEvent.click(toggle);
    expect(set).toHaveBeenCalledWith({ floatBarBatteryStyle: true });
  });

  it("disables the battery-style toggle when float bar is off", () => {
    render(
      <FloatBarSettingsSection
        settings={settings({ floatBarEnabled: false })}
        saving={false}
        set={vi.fn()}
      />,
    );

    expect(screen.getByLabelText("FloatBarBatteryStyleLabel")).toBeDisabled();
  });

  it("renders and toggles the show-remaining setting", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={set} />,
    );

    const toggle = screen.getByLabelText("FloatBarShowRemainingLabel");
    expect(toggle).toBeEnabled();
    expect(toggle).not.toBeChecked();

    fireEvent.click(toggle);
    expect(set).toHaveBeenCalledWith({ floatBarShowRemaining: true });
  });

  it("reflects an enabled show-remaining setting as checked", () => {
    render(
      <FloatBarSettingsSection
        settings={settings({ floatBarShowRemaining: true })}
        saving={false}
        set={vi.fn()}
      />,
    );

    expect(screen.getByLabelText("FloatBarShowRemainingLabel")).toBeChecked();
  });

  it("disables the show-remaining toggle when float bar is off", () => {
    render(
      <FloatBarSettingsSection
        settings={settings({ floatBarEnabled: false })}
        saving={false}
        set={vi.fn()}
      />,
    );

    expect(screen.getByLabelText("FloatBarShowRemainingLabel")).toBeDisabled();
  });

  it("shows all battery slots selected for the default empty list", () => {
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={vi.fn()} />,
    );

    expect(screen.getByLabelText("PanelFiveHours")).toBeChecked();
    expect(screen.getByLabelText("ProviderWeeklyLabel")).toBeChecked();
    expect(screen.getByLabelText("FloatBarBatterySlotMonthly")).toBeChecked();
    expect(screen.getByLabelText("FloatBarBatterySlotFallback")).toBeChecked();
  });

  it("persists the remaining battery slots after one slot is unchecked", () => {
    const set = vi.fn();
    render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={set} />,
    );

    fireEvent.click(screen.getByLabelText("PanelFiveHours"));

    expect(set).toHaveBeenCalledWith({
      floatBarBatterySlots: ["weekly", "monthly", "fallback"],
    });
  });

  it("ignores unknown stored battery slots when rendering selection state", () => {
    render(
      <FloatBarSettingsSection
        settings={settings({ floatBarBatterySlots: ["weekly", "unknown"] })}
        saving={false}
        set={vi.fn()}
      />,
    );

    expect(screen.getByLabelText("PanelFiveHours")).not.toBeChecked();
    expect(screen.getByLabelText("ProviderWeeklyLabel")).toBeChecked();
    expect(screen.getByLabelText("FloatBarBatterySlotMonthly")).not.toBeChecked();
    expect(screen.getByLabelText("FloatBarBatterySlotFallback")).not.toBeChecked();
  });

  it("disables battery slot selection when battery style is off or the bar is off", () => {
    const { rerender } = render(
      <FloatBarSettingsSection settings={settings()} saving={false} set={vi.fn()} />,
    );

    expect(screen.getByLabelText("ProviderWeeklyLabel")).toBeDisabled();

    rerender(
      <FloatBarSettingsSection
        settings={settings({ floatBarBatteryStyle: true, floatBarEnabled: false })}
        saving={false}
        set={vi.fn()}
      />,
    );
    expect(screen.getByLabelText("ProviderWeeklyLabel")).toBeDisabled();
  });

  it("persists the full percent checkbox independently and disables it when battery style is off", () => {
    const set = vi.fn();
    const { rerender } = render(
      <FloatBarSettingsSection
        settings={settings({ floatBarBatteryStyle: true })}
        saving={false}
        set={set}
      />,
    );

    const checkbox = screen.getByLabelText("FloatBarBatteryFullPercentLabel");
    expect(checkbox).not.toBeChecked();
    expect(checkbox).toBeEnabled();

    fireEvent.click(checkbox);
    expect(set).toHaveBeenCalledWith({ floatBarBatteryFullPercent: true });

    rerender(
      <FloatBarSettingsSection
        settings={settings({ floatBarBatteryStyle: false, floatBarBatteryFullPercent: true })}
        saving={false}
        set={set}
      />,
    );
    expect(screen.getByLabelText("FloatBarBatteryFullPercentLabel")).toBeChecked();
    expect(screen.getByLabelText("FloatBarBatteryFullPercentLabel")).toBeDisabled();
  });
});
