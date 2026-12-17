<script setup lang="ts">
import { onMounted, ref } from "vue";
import { ChevronRight, FileUp, X } from "lucide-vue-next";
import TableSidebar from "./components/TableSidebar.vue";
import ImportDialog from "./components/ImportDialog.vue";
import ImportReport from "./components/ImportReport.vue";
import BrokenFileBanner from "./components/BrokenFileBanner.vue";
import TeamFileDialog from "./components/TeamFileDialog.vue";
import TeamFileReport from "./components/TeamFileReport.vue";
import FillFocus from "./components/FillFocus.vue";
import FillView from "./views/FillView.vue";
import MatrixView from "./views/MatrixView.vue";
import QueryView from "./views/QueryView.vue";
import ReferenceView from "./views/ReferenceView.vue";
import RelationsView from "./views/RelationsView.vue";
import StartView from "./views/StartView.vue";
import TableView from "./views/TableView.vue";
import {
  errorMessage,
  openDroppedFiles,
  refreshRelations,
  refreshStatus,
  refreshTables,
  selectedTable,
  state,
  teamReportPage,
  watchAssistantChanges,
} from "./store";
import { listenForDroppedFiles } from "./pickFiles";

const dropHover = ref(false);

onMounted(async () => {
  watchAssistantChanges();
  try {
    await Promise.all([refreshStatus(), refreshTables(), refreshRelations()]);
  } catch (error) {
    state.notice = errorMessage(error);
  }
  await listenForDroppedFiles(
    (paths) => openDroppedFiles(paths),
    (hovering) => (dropHover.value = hovering),
  );
});
</script>

<template>
  <FillFocus :key="state.fill.focus?.pass" v-if="state.page === 'fill' && state.fill.focus" />
  <div v-else class="layout">
    <TableSidebar />
    <main class="panel">
      <header class="topbar">
        <button class="crumb" @click="state.page = 'start'">matchduck</button>
        <template v-if="selectedTable">
          <ChevronRight :size="14" class="crumb-separator" />
          <span class="crumb current">{{ selectedTable.name }}</span>
        </template>
        <template v-else-if="state.page === 'relations'">
          <ChevronRight :size="14" class="crumb-separator" />
          <span class="crumb current">Relations</span>
        </template>
        <template v-else-if="state.page === 'reference'">
          <ChevronRight :size="14" class="crumb-separator" />
          <span class="crumb current">Reference</span>
        </template>
        <template v-else-if="state.page === 'fill'">
          <ChevronRight :size="14" class="crumb-separator" />
          <span class="crumb current">Fill</span>
        </template>
        <template v-else-if="state.page === 'matrix'">
          <ChevronRight :size="14" class="crumb-separator" />
          <span class="crumb current">Matrix</span>
        </template>
        <template v-else-if="state.page === 'query'">
          <ChevronRight :size="14" class="crumb-separator" />
          <span class="crumb current">Query</span>
        </template>
      </header>

      <div v-if="state.notice && state.notice !== state.brokenFile?.message" class="notice">
        <span>{{ state.notice }}</span>
        <button class="icon-button" @click="state.notice = null"><X :size="13" /></button>
      </div>
      <BrokenFileBanner v-if="state.brokenFile" :kind="state.brokenFile.kind" :message="state.brokenFile.message" />
      <ImportReport v-if="state.lastImport" :outcomes="state.lastImport" />
      <TeamFileReport v-if="state.teamReport && state.page === teamReportPage(state.teamReport)" :report="state.teamReport" />

      <Transition name="fade">
        <div
          v-if="state.importing || state.changingRelations || state.changingReference || state.fill.running || state.teamWorking"
          class="progress"
          role="progressbar"
          aria-label="Working"
        >
          <span />
        </div>
      </Transition>

      <section class="content">
        <TableView v-if="selectedTable" :key="selectedTable.name" :table="selectedTable" />
        <RelationsView v-else-if="state.page === 'relations'" />
        <QueryView v-else-if="state.page === 'query'" />
        <ReferenceView v-else-if="state.page === 'reference'" />
        <FillView v-else-if="state.page === 'fill'" />
        <MatrixView v-else-if="state.page === 'matrix'" />
        <StartView v-else />
      </section>

      <ImportDialog v-if="state.pendingImport" :key="state.pendingImport.paths.join('|')" :plan="state.pendingImport.plan" />
      <TeamFileDialog v-if="state.teamFile" :key="state.teamFile.path" :file="state.teamFile" />

      <div v-if="dropHover" class="drop-overlay">
        <FileUp :size="22" />
        Drop CSV, Excel, or SQL dump files to import them, or a team file to open it
      </div>
    </main>
  </div>
</template>

<style scoped>
.layout {
  display: flex;
  height: 100%;
}

.panel {
  position: relative;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
  margin: var(--space-xs) var(--space-xs) var(--space-xs) 0;
  border: 1px solid var(--hairline);
  border-radius: var(--radius-lg);
  background: var(--surface-1);
  overflow: hidden;
}

.topbar {
  display: flex;
  align-items: center;
  gap: var(--space-xs);
  height: 48px;
  padding: 0 var(--space-md);
  border-bottom: 1px solid var(--hairline);
  flex: none;
}

.crumb {
  padding: 0;
  border: 0;
  background: none;
  color: var(--ink-subtle);
}

.crumb.current {
  color: var(--ink);
  font-weight: 500;
}

.crumb-separator {
  color: var(--ink-tertiary);
}

.notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-sm);
  margin: var(--space-sm) var(--space-md) 0;
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--surface-2);
  border: 1px solid var(--hairline);
  overflow-wrap: anywhere;
}

.content {
  flex: 1;
  overflow: auto;
  padding: var(--space-sm) var(--space-md) var(--space-md);
}

.progress {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 2px;
  overflow: hidden;
  z-index: 6;
}

.progress span {
  position: absolute;
  inset: 0 auto 0 0;
  width: 35%;
  background: var(--ink-subtle);
  animation: progress-slide 1.1s ease-in-out infinite;
}

@keyframes progress-slide {
  from {
    transform: translateX(-100%);
  }
  to {
    transform: translateX(300%);
  }
}

.fade-enter-active,
.fade-leave-active {
  transition: opacity 200ms ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}

.drop-overlay {
  position: absolute;
  inset: 0;
  z-index: 7;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: var(--space-xs);
  background: var(--surface-1);
  border: 2px dashed var(--hairline-strong);
  border-radius: var(--radius-lg);
  color: var(--ink-subtle);
  font-weight: 500;
}
</style>
