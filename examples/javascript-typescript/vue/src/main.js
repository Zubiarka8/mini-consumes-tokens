import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import router from "./router";
// Bootstrap first so the app stylesheet can override it; Vite bundles both from node_modules.
import "bootstrap/dist/css/bootstrap.min.css";
import "./style.css";

createApp(App).use(createPinia()).use(router).mount("#app");
