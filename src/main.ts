import { createApp } from "vue";
import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-sans/600.css";
import "@fontsource/ibm-plex-mono/400.css";
import "./styles.css";
import App from "./App.vue";
import { errorMessage, state } from "./store";

const app = createApp(App);
// A rendering error stops Vue from updating the page; show it instead of a frozen window.
app.config.errorHandler = (error) => {
  console.error(error);
  state.importing = false;
  state.changingRelations = false;
  state.notice = `Something went wrong in the window: ${errorMessage(error)}`;
};
app.mount("#app");
