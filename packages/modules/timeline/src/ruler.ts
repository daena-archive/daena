import type { Timeline } from "vis-timeline";
import { translatePluginText as t } from "../../plugin-i18n.ts";
import { calendarDivisions, type CalendarDefinition } from "./calendar.ts";

// This adapter is the only geometry dependency on vis's DOM. Keep the
// library's top panel in flow so switching rulers never moves a lane.
export function attachRuler(canvas: HTMLElement, chart: Timeline, calendar: CalendarDefinition | null) {
  const ruler = document.createElement("div");
  ruler.className = "calendar-ruler";
  canvas.append(ruler);
  const plot = canvas.querySelector<HTMLElement>(".vis-panel.vis-center:not(.vis-background)");
  const redraw = () => {
    if (!plot || !calendar) return;
    const { start, end } = chart.getWindow();
    const bounds = plot.getBoundingClientRect();
    const divisions = calendarDivisions(calendar, +start, +end, bounds.width);
    canvas.classList.toggle("custom-ruler", !!divisions);
    ruler.replaceChildren();
    if (!divisions) return;
    const outer = canvas.getBoundingClientRect();
    const left = bounds.left - outer.left;
    ruler.style.height = bounds.top - outer.top + "px";
    const year = document.createElement("strong");
    year.style.width = left + "px";
    year.textContent = t("Year {year}", { year: divisions.firstYear });
    ruler.append(year);
    let prior: HTMLElement | undefined;
    let lastYear = divisions.firstYear;
    for (const tick of divisions.ticks) {
      const x = (tick.time - +start) * bounds.width / (+end - +start);
      if (x < 0 || x >= bounds.width) continue;
      const label = document.createElement("span");
      label.dataset.time = String(tick.time);
      label.style.left = left + x + "px";
      label.style.setProperty("--grid-height", bounds.height + "px");
      const showYear = tick.year !== lastYear;
      if (prior) prior.style.width = left + x - parseFloat(prior.style.left) + "px";
      label.style.width = bounds.width - x + "px";
      const text = document.createElement("b");
      text.textContent = tick.month
        ? (showYear ? tick.year + " · " : "") + tick.month.name
        : String(tick.year);
      label.append(text);
      prior = label;
      lastYear = tick.year;
      ruler.append(label);
    }
  };
  const observer = new ResizeObserver(redraw);
  if (plot && calendar) observer.observe(plot);
  chart.on("changed", redraw);
  redraw();
  return () => {
    chart.off("changed", redraw);
    observer.disconnect();
    canvas.classList.remove("custom-ruler");
    ruler.remove();
  };
}
