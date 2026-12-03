import { AppState } from '../state/appState.js';
import { showToast } from '../utils/index.js';
import {
  applySidebarState,
  cleanupOrphanedCards,
  getSidebarState,
  loadInitialData,
  renderBoard,
  renderSidebar
} from './index.js';
import { hideImagePreview } from './images/reference-images.js';

export function updateCardColorsButtonState() {
  const toggleColorBtn = document.getElementById('toggleColorBtn');
  if (toggleColorBtn) {
    const showColors = AppState.getShowCompiledColors();
    if (showColors) {
      toggleColorBtn.classList.add('active');
    } else {
      toggleColorBtn.classList.remove('active');
    }
  }
}
export async function refreshUI() {
  try {
    const state = getSidebarState();
    hideImagePreview();
    await loadInitialData();
    applySidebarState(state);
    cleanupOrphanedCards();
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer) {
      renderSidebar(window.sidebarTree, foldersContainer);
    }
    renderBoard();
  } catch (error) {
    console.error('Error refreshing UI:', error);
    showToast('Error refreshing UI. Please try again.', 'error');
  }
}
export function handleSearch(event) {
  const searchTerm = event.target.value;
  AppState.setCurrentSearchTerm(searchTerm);
  const snippets = AppState.getSnippets();

  // Preserve the current expanded state of folders
  const currentState = getSidebarState();
  // Re-render the sidebar with the new search term
  const foldersContainer = document.getElementById('foldersContainer');
  if (foldersContainer && window.sidebarTree) {
    renderSidebar(window.sidebarTree, foldersContainer);
    // Restore the expanded state
    applySidebarState(currentState);
  }
}

export * from './background-color.js';
export * from './images/live-preview.js';
export * from './images/reference-images.js';
