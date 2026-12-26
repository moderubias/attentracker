import App from "./App.svelte";
import { mount } from "svelte";
import { applyAppearance, appearance } from "./lib/appearance.svelte";
import "./style.css";

// Apply saved appearance before the first render so a chosen theme never
// flashes the default. Reading through the reactive proxy works in plain
// TypeScript; runes only compile inside .svelte and .svelte.ts modules.
applyAppearance(appearance);

mount(App, { target: document.getElementById("app")! });
