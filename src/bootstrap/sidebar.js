import { AppState } from '../state/appState.js';
import {
  createBoardElement,
  createFolderElement,
  createSnippetElement
} from '../components/Sidebar/index.js';
import { addImagePreviewToSidebar } from './index.js';
import { showToast } from '../utils/index.js';
import { onBoardSwitch } from './ui.js';
import {
  handleBoardDrop,
  handleFolderDrop,
  handleSnippetDrop
} from './sidebar/drop-handlers.js';
import {
  deleteFolder,
  openBoardModalInFolder,
  openFolderModal,
  openSnippetModal,
  showInlineFolderCreation
} from './sidebar/item-actions.js';
import { filterTreeBySearch, sortEntries } from './sidebar/search.js';

// Utility to clean up tooltips and drag-over classes
function cleanupSidebarArtifacts() {
  // Remove all snippet tooltips
  document
    .querySelectorAll('.snippet-tooltip, .custom-folder-tooltip')
    .forEach(el => el.remove());
  // Remove all drag-over classes
  document
    .querySelectorAll('.drag-over')
    .forEach(el => el.classList.remove('drag-over'));
}
export function renderSidebar(tree, container, depth = 0, parentPath = '') {
  if (depth === 0) {
    // Clean up any leftover tooltips or drag-over classes before rendering
    cleanupSidebarArtifacts();
    // Safety: Only clear if container is the foldersContainer, not the whole sidebar
    if (container.id === 'foldersContainer') {
      container.innerHTML = '';
    } else {
      console.warn(
        '[Sidebar] Refusing to clear container that is not #foldersContainer:',
        container
      );
    }
  }
  const filteredTree = filterTreeBySearch(tree);
  // Only sort at root level; for folder children, sort folders, then boards, then snippets
  let sortedTree;
  if (depth === 0) {
    sortedTree = sortEntries(filteredTree);
  } else {
    // For folder children: folders first, then boards, then snippets
    const folders = filteredTree.filter(e => e.type === 'folder');
    const boards = filteredTree.filter(e => e.type === 'board');
    const snippets = filteredTree.filter(e => e.type === 'snippet');
    sortedTree = [
      ...sortEntries(folders),
      ...sortEntries(boards),
      ...sortEntries(snippets)
    ];
  }
  for (let i = 0; i < sortedTree.length; i++) {
    const entry = sortedTree[i];
    const isLast = i === sortedTree.length - 1;
    if (entry.type === 'folder') {
      // Compute the full path for this folder
      const fullPath = parentPath ? `${parentPath}/${entry.name}` : entry.name;
      const folderElement = createFolderElement({
        name: entry.name,
        id: `folder-${fullPath.replace(/[\\/]/g, '-')}`,
        path: fullPath,
        depth,
        isLast,
        eventHandlers: {
          handleSnippetDrop,
          handleBoardDrop,
          handleFolderDrop, // <-- add this
          openFolderModal,
          openSnippetModal,
          openBoardModalInFolder,
          deleteFolder,
          showInlineFolderCreation // <-- add this
        }
      });
      container.appendChild(folderElement);
      const subContainer = folderElement.querySelector('.folder-content');
      if (entry.children && entry.children.length > 0) {
        // Sort children: folders first, then boards, then snippets, all alphabetically
        const childrenSorted = [...entry.children].sort((a, b) => {
          if (a.type === b.type) {
            const nameA = a.name || '';
            const nameB = b.name || '';
            return nameA.localeCompare(nameB);
          }
          if (a.type === 'folder') return -1;
          if (b.type === 'folder') return 1;
          if (a.type === 'board') return -1;
          if (b.type === 'board') return 1;
          return 0;
        });
        renderSidebar(childrenSorted, subContainer, depth + 1, fullPath);
      }
    } else if (entry.type === 'snippet') {
      // Use the content directly from the tree entry
      const snippetContent = entry.content;
      if (snippetContent) {
        const snippetElement = createSnippetElement({
          snippet: snippetContent,
          id: `snippet-${entry.path.replace(/[\\/]/g, '-')}`,
          path: entry.path,
          depth,
          isLast
        });
        container.appendChild(snippetElement);
      } else {
        console.warn('[Sidebar] Snippet entry has no content:', entry);
      }
    } else if (entry.type === 'board') {
      // Get full board data from boards array to include images
      const boards = AppState.getBoards();
      const fullBoardData =
        boards.find(b => b.name === entry.content.name) || entry.content;
      const boardElement = createBoardElement({
        board: fullBoardData,
        id: `board-${entry.path.replace(/[\\/]/g, '-')}`,
        path: entry.path,
        depth,
        isLast,
        eventHandlers: {
          setCurrentBoard: async boardId => {
            const { setCurrentBoard } = await import('./boards.js');
            await setCurrentBoard(boardId);
            await onBoardSwitch(); // Call onBoardSwitch after board switch
          },
          hideImagePreview: () => {
            // Hide image preview if it exists
            const preview = document.querySelector('.image-preview');
            if (preview) {
              preview.remove();
            }
          },
          showImagePreview: (images, element) => {
            // Show image preview functionality
            // This can be implemented later if needed
          },
          filterByTag,
          showBoardFileContextMenu: (e, board, path) => {
            // Context menu functionality can be implemented later
          }
        }
      });
      container.appendChild(boardElement);
    }
  }
  if (depth === 0) {
    feather.replace();
    addImagePreviewToSidebar();
    // Ensure root drop zone is properly set up
    const rootDropZone = document.getElementById('rootDropZone');
    if (rootDropZone) {
      // Make sure the root drop zone is visible and properly styled
      rootDropZone.style.display = 'flex';
    }
  }
}
export function getSidebarState() {
  const expandedFolders = new Set();
  document.querySelectorAll('.folder:not(.collapsed)').forEach(folderEl => {
    if (folderEl.dataset.path) {
      expandedFolders.add(folderEl.dataset.path);
    }
  });
  return expandedFolders;
}
export function applySidebarState(state) {
  if (!state) return;
  state.forEach(path => {
    const folderId = `folder-${path.replace(/[\\/]/g, '-')}`;
    const folderEl = document.getElementById(folderId);
    if (folderEl && folderEl.classList.contains('collapsed')) {
      folderEl.classList.remove('collapsed');
      const icon = folderEl.querySelector('.collapse-icon');
      icon.setAttribute('data-feather', 'chevron-down');
    }
  });
  feather.replace();
}
let partialUpdateTimeout = null;
export function schedulePartialSidebarUpdate(boardId) {
  if (partialUpdateTimeout) {
    clearTimeout(partialUpdateTimeout);
  }
  partialUpdateTimeout = setTimeout(() => {
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer && window.sidebarTree) {
      // Preserve the current expanded state of folders
      const currentState = getSidebarState();
      // Re-render the sidebar
      renderSidebar(window.sidebarTree, foldersContainer);
      // Restore the expanded state
      applySidebarState(currentState);
    }
    partialUpdateTimeout = null;
  }, 100); // Debounce for 100ms
}
export function filterByTag(tag) {
  if (typeof tag !== 'string') {
    return;
  }
  const searchInput = document.getElementById('tagSearchInput');
  const foldersContainer = document.getElementById('foldersContainer');
  if (searchInput && foldersContainer && window.sidebarTree) {
    searchInput.value = tag;
    AppState.setCurrentSearchTerm(tag);
    renderSidebar(window.sidebarTree, foldersContainer);
    // Show the clear button when a tag is clicked
    const clearBtn = document.getElementById('clearSearchBtn');
    if (clearBtn) {
      clearBtn.style.display = 'block';
    }
  } else {
  }
}
// After loading initial data, run a migration to fix old board card snippetPaths
export async function migrateBoardCardSnippetPaths() {
  const snippets = AppState.getSnippets();
  const snippetKeys = Object.keys(snippets);
  const boards = AppState.getBoards();
  let updated = false;
  for (const board of boards) {
    if (Array.isArray(board.cards)) {
      for (const card of board.cards) {
        // If the card's snippetPath is not found, try to find a normalized match
        if (!snippets[card.snippetPath]) {
          // Try to find a match ignoring slashes
          const normalized = card.snippetPath.replace(/\\/g, '/');
          const match = snippetKeys.find(
            key =>
              key.endsWith(`/${normalized}`) ||
              key === normalized ||
              key.replace(/\\/g, '/') === normalized
          );
          if (match) {
            card.snippetPath = match;
            updated = true;
          }
        }
      }
    }
  }
  if (updated) {
    const { saveApplicationState } = await import('./state.js');
    await saveApplicationState();
    const { showToast } = await import('../utils/index.js');
    showToast('Migrated old board card snippet paths', 'success');
  }
}
export function setSort(field, direction) {
  try {
    // Update the sort configuration in AppState
    AppState.setSortConfig({ field, direction });
    // Re-render the sidebar to apply the new sorting
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer && window.sidebarTree) {
      // Preserve the current expanded state of folders
      const currentState = getSidebarState();
      // Re-render the sidebar with new sorting
      renderSidebar(window.sidebarTree, foldersContainer);
      // Restore the expanded state
      applySidebarState(currentState);
    }
  } catch (error) {
    console.error('Error setting sort:', error);
  }
}
export function collapseAllFolders() {
  try {
    const collapseBtn = document.getElementById('collapseAllBtn');
    const icon = collapseBtn?.querySelector('i[data-feather]');
    // Get all folders including nested ones - this should get ALL folders at any nesting level
    const allFolders = document.querySelectorAll('.folder');
    // Check current state of all folders
    const folderStates = Array.from(allFolders).map(folder => ({
      element: folder,
      isCollapsed: folder.classList.contains('collapsed'),
      path: folder.dataset.path || 'unknown'
    }));

    const allCollapsed = folderStates.every(folder => folder.isCollapsed);
    if (allCollapsed) {
      // Expand all folders (including nested ones)
      allFolders.forEach((folder, index) => {
        folder.classList.remove('collapsed');
        const folderIcon = folder.querySelector('.collapse-icon');
        if (folderIcon) {
          folderIcon.setAttribute('data-feather', 'chevron-down');
        }
      });
      // Update button icon to point up (indicating next action will be collapse)
      if (icon) {
        icon.setAttribute('data-feather', 'chevrons-up');
      }
      if (collapseBtn) {
        collapseBtn.title = 'Collapse all folders';
      }
    } else {
      // Collapse all folders (including nested ones)
      allFolders.forEach((folder, index) => {
        folder.classList.add('collapsed');
        const folderIcon = folder.querySelector('.collapse-icon');
        if (folderIcon) {
          folderIcon.setAttribute('data-feather', 'chevron-right');
        }
      });
      // Update button icon to point down (indicating next action will be expand)
      if (icon) {
        icon.setAttribute('data-feather', 'chevrons-down');
      }
      if (collapseBtn) {
        collapseBtn.title = 'Expand all folders';
      }
    }
    // Update feather icons with a small delay to ensure DOM changes are processed
    setTimeout(() => {
      if (
        typeof feather !== 'undefined' &&
        typeof feather.replace === 'function'
      ) {
        feather.replace();
      }
    }, 10);
  } catch (error) {
    console.error('Error toggling folder collapse state:', error);
  }
}

export * from './sidebar/drop-handlers.js';
export * from './sidebar/item-actions.js';
export * from './sidebar/search.js';
