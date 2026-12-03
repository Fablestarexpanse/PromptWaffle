import { AppState } from '../../state/appState.js';
import {
  escapeHtml,
  safeElectronAPICall,
  safeElementOperation
} from '../../utils/index.js';
import { showToast } from '../../utils/index.js';
import { saveBoards } from '../state.js';
import {
  filterByTag,
  refreshUI,
  schedulePartialSidebarUpdate
} from '../index.js';
import { renderBoard } from '../boards.js';

export function renderBoardSelector() {
  const selectorContainer = document.querySelector(
    '.board-header .header-left'
  );
  if (!selectorContainer) return;
  // Remove existing selector if it exists
  const existingSelector = document.getElementById('boardSelector');
  if (existingSelector) {
    existingSelector.remove();
  }
  const boards = AppState.getBoards();
  const activeBoardId = AppState.getActiveBoardId();
  const selector = document.createElement('select');
  selector.id = 'boardSelector';
  selector.className = 'board-selector';
  boards.forEach(board => {
    const option = document.createElement('option');
    option.value = board.id;
    option.textContent = board.name;
    if (board.id === activeBoardId) {
      option.selected = true;
    }
    selector.appendChild(option);
  });
  selector.addEventListener('change', async e => {
    const newBoardId = e.target.value;
    await setCurrentBoard(newBoardId);
    await renderBoard();
  });
  selectorContainer.insertBefore(selector, selectorContainer.firstChild);
}

export function populateBoardSelectDropdown() {
  const boardSelect = document.getElementById('boardSelect');
  if (!boardSelect) {
    console.warn('Board select dropdown not found');
    return;
  }

  // Clear existing options except the first placeholder
  while (boardSelect.children.length > 1) {
    boardSelect.removeChild(boardSelect.lastChild);
  }

  const boards = AppState.getBoards();
  if (!boards || boards.length === 0) {
    console.warn('No boards available to populate dropdown');
    return;
  }

  const activeBoardId = AppState.getActiveBoardId();

  // Add all boards to the dropdown
  boards.forEach(board => {
    if (board && board.id) {
      const option = document.createElement('option');
      option.value = board.id;
      option.textContent = board.name || 'Untitled Board';
      if (board.id === activeBoardId) {
        option.selected = true;
      }
      boardSelect.appendChild(option);
    }
  });

  console.log(`Populated board dropdown with ${boards.length} board(s)`);
}
export function updateBoardTagsDisplay() {
  const tagsContainer = document.getElementById('boardTagsDisplay');
  if (!tagsContainer) return;
  const activeBoard = getActiveBoard();
  tagsContainer.innerHTML = '';
  if (activeBoard && activeBoard.tags && activeBoard.tags.length > 0) {
    activeBoard.tags.forEach(tag => {
      const tagElement = document.createElement('span');
      tagElement.className = 'board-tag';
      tagElement.textContent = tag;
      tagElement.onclick = () => filterByTag(tag);
      tagsContainer.appendChild(tagElement);
    });
  }
}
export async function openNewBoardModal(parentId = null) {
  try {
    const modal = document.getElementById('boardModal');
    if (!modal) {
      console.error('Board modal not found');
      return;
    }
    const title = document.getElementById('boardModalTitle');
    if (title) {
      title.textContent = 'Create Board';
    }
    const nameInput = document.getElementById('boardNameInput');
    if (nameInput) {
      nameInput.value = '';
    }
    const tagsInput = document.getElementById('boardTagsInput');
    if (tagsInput) {
      tagsInput.value = '';
    }
    const createBtn = document.getElementById('createBoardConfirmBtn');
    if (createBtn) {
      createBtn.textContent = 'Create';
    }
    // Populate folder dropdown
    const folderSelect = document.getElementById('boardFolderSelect');
    if (folderSelect && window.sidebarTree) {
      // Import the functions we need
      const { getAllFolders, populateFolderDropdown } = await import(
        '../sidebar.js'
      );
      const folders = getAllFolders(window.sidebarTree);
      populateFolderDropdown(folderSelect, folders, parentId || '');
    }
    // Store parent ID for board creation
    if (parentId && typeof parentId === 'string') {
      modal.dataset.parentId = parentId;
    } else {
      delete modal.dataset.parentId;
    }
    // Reset modal state
    modal.dataset.editMode = 'false';
    delete modal.dataset.editBoardId;
    modal.style.display = 'flex';
    // Focus name input safely
    if (nameInput) {
      nameInput.focus();
    }
    // Ensure feather icons are rendered
    try {
      if (typeof feather !== 'undefined') {
        feather.replace();
      }
    } catch (iconError) {
      console.warn('Error replacing feather icons:', iconError);
    }
  } catch (error) {
    console.error('Error opening new board modal:', error);
  }
}
export function closeBoardModal() {
  try {
    const modal = safeElementOperation(
      document.getElementById('boardModal'),
      modalEl => {
        if (modalEl) {
          modalEl.style.display = 'none';
        }
      }
    );
    // Clear form safely
    safeElementOperation(document.getElementById('boardNameInput'), inputEl => {
      if (inputEl) {
        inputEl.value = '';
      }
    });
    safeElementOperation(document.getElementById('boardTagsInput'), tagsEl => {
      if (tagsEl) {
        tagsEl.value = '';
      }
    });
    safeElementOperation(
      document.getElementById('boardFolderSelect'),
      folderEl => {
        if (folderEl) {
          folderEl.innerHTML = '';
        }
      }
    );
    // Clear edit mode data safely
    safeElementOperation(document.getElementById('boardModal'), modalEl => {
      if (modalEl) {
        delete modalEl.dataset.editMode;
        delete modalEl.dataset.editBoardId;
        delete modalEl.dataset.folderPath;
        delete modalEl.dataset.parentId;
      }
    });
    // Reset modal title and button safely
    safeElementOperation(
      document.getElementById('boardModalTitle'),
      titleEl => {
        if (titleEl) {
          titleEl.textContent = 'Create Board';
        }
      }
    );
    safeElementOperation(
      document.getElementById('createBoardConfirmBtn'),
      btnEl => {
        if (btnEl) {
          btnEl.textContent = 'Create';
        }
      }
    );
  } catch (error) {
    console.error('Error closing board modal:', error);
  }
}
export async function createNewBoard() {
  try {
    const modal = document.getElementById('boardModal');
    if (!modal) {
      console.error('Board modal not found');
      return;
    }
    const nameInput = document.getElementById('boardNameInput');
    if (!nameInput) {
      console.error('Board name input not found');
      return;
    }
    const tagsInput = document.getElementById('boardTagsInput');
    if (!tagsInput) {
      console.error('Board tags input not found');
      return;
    }
    const folderSelect = document.getElementById('boardFolderSelect');
    if (!folderSelect) {
      console.error('Board folder select not found');
      return;
    }
    const boardName = String(nameInput.value || '').trim();
    const tagsText = String(tagsInput.value || '').trim();
    const selectedFolder = String(folderSelect.value || '').trim();
    // Validate board name
    if (!boardName) {
      showToast('Please enter a board name', 'error');
      return;
    }
    if (boardName.length > 100) {
      showToast('Board name is too long (max 100 characters)', 'error');
      return;
    }
    // Parse tags (split by comma and clean up)
    const tags = tagsText
      ? tagsText
          .split(',')
          .map(tag => String(tag).trim())
          .filter(tag => tag.length > 0 && tag.length <= 50)
      : [];
    // Validate tags
    if (tags.length > 20) {
      showToast('Too many tags (max 20)', 'error');
      return;
    }
    if (modal.dataset.editMode === 'file') {
      // This part should be moved to a different function
    } else {
      // Create new board
      try {
        const newBoard = {
          id: `board-${Date.now()}`,
          name: boardName,
          tags,
          cards: [],
          groups: [],
          images: [],
          createdAt: new Date().toISOString(),
          modifiedAt: new Date().toISOString()
        };
        // Validate board object
        if (!newBoard.id || !newBoard.name) {
          console.error('Invalid board object created:', newBoard);
          showToast('Error: Failed to create board data', 'error');
          return;
        }
        // Generate safe filename
        const safeName = boardName.replace(/[^a-z0-9]/gi, '_').toLowerCase();
        const fileName = `${safeName}_${Date.now()}.json`;
        // Determine file path based on selected folder
        let filePath = fileName;
        if (selectedFolder) {
          filePath = `${selectedFolder}/${fileName}`;
        } else if (modal.dataset.folderPath) {
          filePath = `${modal.dataset.folderPath}/${fileName}`;
        } else if (modal.dataset.parentId) {
          filePath = `${modal.dataset.parentId}/${fileName}`;
        }
        const boardData = JSON.stringify(newBoard, null, 2);
        if (!boardData) {
          console.error('Failed to serialize new board data');
          showToast('Error: Failed to prepare board data', 'error');
          return;
        }
        await safeElectronAPICall(
          'writeFile',
          `snippets/${filePath}`,
          boardData
        );
        // Add filePath to the board object
        newBoard.filePath = filePath;
        // Add to boards array
        const boards = AppState.getBoards();
        boards.push(newBoard);
        AppState.setBoards(boards);
        closeBoardModal();
        // Refresh the UI to show the new board
        try {
          await refreshUI();
        } catch (refreshError) {
          console.error(
            'Error refreshing UI after board creation:',
            refreshError
          );
          // Fallback: just render the board selector and current board
          try {
            renderBoardSelector();
            await renderBoard();
            updateBoardTagsDisplay();
          } catch (fallbackError) {
            console.error('Error in fallback UI refresh:', fallbackError);
          }
        }
        showToast(`Created new board: "${boardName}"`, 'success');
      } catch (createError) {
        console.error('Error creating new board:', createError);
        showToast('Error creating new board', 'error');
      }
    }
  } catch (error) {
    console.error('Error in createNewBoard:', error);
    showToast('Error creating board', 'error');
  }
}
export function getActiveBoard() {
  try {
    let currentBoard = AppState.getCurrentBoard();
    const boards = AppState.getBoards();
    if (!currentBoard && boards.length > 0) {
      currentBoard = boards[0];
      AppState.setCurrentBoard(currentBoard);
    }
    return currentBoard;
  } catch (error) {
    console.error('Error getting active board:', error);
    return null;
  }
}
export function updateCurrentBoardInfo() {
  const infoDiv = document.getElementById('currentBoardInfo');
  if (!infoDiv) return;
  const board = AppState.getCurrentBoard();
  if (!board) {
    infoDiv.innerHTML = '';
    return;
  }
  let html =
    '<span class="current-board-label">Current Board:</span> <span class="current-board-icon"><i data-feather="layout"></i></span>';
  if (board.tags && board.tags.length > 0) {
    html += ` <span class="current-board-tags">${board.tags.map(tag => `<span class="board-tag">${escapeHtml(tag)}</span>`).join('')}</span>`;
  }
  html += ` <span class="current-board-name">${escapeHtml(board.name || 'Untitled')}</span>`;
  infoDiv.innerHTML = html;
  if (window.feather) window.feather.replace();
}
export async function setCurrentBoard(boardId) {
  try {
    if (!boardId || typeof boardId !== 'string') {
      console.error('Invalid boardId provided to setCurrentBoard:', boardId);
      return;
    }
    const boards = AppState.getBoards();
    const board = boards.find(b => b && b.id === boardId);
    if (!board) {
      console.warn('Board not found, falling back to first board:', boardId);
      if (boards.length > 0) {
        AppState.setCurrentBoard(boards[0]);
      } else {
        console.error('No boards available');
        return;
      }
    } else {
      AppState.setCurrentBoard(board);
    }
    // Update the active board ID in AppState
    AppState.setActiveBoardId(boardId);
    // Save to localStorage safely
    try {
      localStorage.setItem(
        'currentBoardId',
        AppState.getCurrentBoard()?.id || ''
      );
    } catch (storageError) {
      console.warn('Error saving current board to localStorage:', storageError);
    }
    // Render UI components
    try {
      renderBoard();
    } catch (renderError) {
      console.error('Error rendering board:', renderError);
    }
    try {
      renderBoardSelector();
    } catch (selectorError) {
      console.error('Error rendering board selector:', selectorError);
    }
    try {
      updateBoardTagsDisplay();
    } catch (tagsError) {
      console.error('Error updating board tags display:', tagsError);
    }
    // Update sidebar to reflect the new active board
    try {
      const { schedulePartialSidebarUpdate } = await import('../sidebar.js');
      schedulePartialSidebarUpdate(boardId);
    } catch (sidebarError) {
      console.error('Error updating sidebar:', sidebarError);
    }

    // Update metadata panel for new board
    try {
      const { metadataPanel } = await import('../../utils/metadata-panel.js');
      metadataPanel.onBoardChange(boardId);
    } catch (metadataError) {
      console.error('Error updating metadata panel:', metadataError);
    }
  } catch (error) {
    console.error('Error setting current board:', error);
  }
}
export function cleanupOrphanedCards() {
  try {
    let totalCleaned = 0;
    const currentBoards = AppState.getBoards();
    const currentSnippets = AppState.getSnippets();
    for (const board of currentBoards) {
      if (!board || !Array.isArray(board.cards)) {
        console.warn('Invalid board found during cleanup:', board);
        continue;
      }
      const originalLength = board.cards.length;
      const validCards = board.cards.filter(card => {
        if (!card || !card.snippetPath) {
          return false;
        }
        const snippet = currentSnippets[card.snippetPath];
        if (!snippet) {
          return false;
        }
        return true;
      });
      if (validCards.length !== board.cards.length) {
        board.cards = validCards;
        totalCleaned += originalLength - validCards.length;
      }
    }
    if (totalCleaned > 0) {
      try {
        saveBoards();
        renderBoard(); // Re-render to update the display
        showToast(
          `Cleaned up ${totalCleaned} orphaned card${totalCleaned > 1 ? 's' : ''}`,
          'info'
        );
      } catch (error) {
        console.error('Error saving boards after cleanup:', error);
        showToast('Error saving cleanup results', 'error');
      }
    }
    return totalCleaned;
  } catch (error) {
    console.error('Error during orphaned cards cleanup:', error);
    showToast('Error cleaning up orphaned cards', 'error');
    return 0;
  }
}

/**
 * Display the board name on the canvas
 */
export function displayBoardNameOnCanvas() {
  const board = getActiveBoard();
  const boardContainer = document.getElementById('promptBoard');
  if (!boardContainer || !board) return;

  // Remove existing board name display if it exists
  const existingName = boardContainer.querySelector('.board-name-display');
  if (existingName) {
    existingName.remove();
  }

  // Create board name display element
  const nameDisplay = document.createElement('div');
  nameDisplay.className = 'board-name-display';
  nameDisplay.innerHTML = `
    <div class="board-name-content">
      <i data-feather="layout"></i>
      <span class="board-name-text">${escapeHtml(board.name || 'Untitled Board')}</span>
    </div>
  `;

  // Insert at the beginning of the board container
  boardContainer.insertBefore(nameDisplay, boardContainer.firstChild);

  // Replace Feather icons
  if (window.feather) {
    window.feather.replace();
  }
}
