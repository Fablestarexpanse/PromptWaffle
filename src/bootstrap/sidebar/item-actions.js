import { AppState } from '../../state/appState.js';
import { showToast } from '../../utils/index.js';
import { showDeleteConfirmation } from '../../utils/confirmationModal.js';
import {
  applySidebarState,
  getSidebarState,
  renderSidebar
} from '../sidebar.js';

export function openFolderModal(path) {
  // Open the folder modal
  const modal = document.getElementById('folderModal');
  if (modal) {
    modal.style.display = 'flex';
    const input = document.getElementById('folderNameInput');
    if (input) input.value = '';
    const confirmBtn = document.getElementById('createFolderConfirmBtn');
    if (confirmBtn) confirmBtn.textContent = 'Create';
    if (input) input.focus();
  }
}
// Helper function to extract all folders from the sidebar tree with hierarchy
export function getAllFolders(tree, folders = [], depth = 0) {
  for (const entry of tree) {
    if (entry.type === 'folder') {
      folders.push({
        name: entry.name,
        path: entry.path,
        depth
      });
      // Recursively get folders from children
      if (entry.children && entry.children.length > 0) {
        getAllFolders(entry.children, folders, depth + 1);
      }
    }
  }
  return folders;
}
export function populateFolderDropdown(
  selectElement,
  folders,
  selectedPath = ''
) {
  // Clear existing options
  selectElement.innerHTML = '';
  // Add default option
  const defaultOption = document.createElement('option');
  defaultOption.value = '';
  defaultOption.textContent = 'Root (no folder)';
  selectElement.appendChild(defaultOption);
  // Add folder options with hierarchy indicators
  folders.forEach(folder => {
    const option = document.createElement('option');
    option.value = folder.path;
    // Use the depth information to create proper indentation
    const indent = '  '.repeat(folder.depth);
    // Check if this is a subfolder (has path separators)
    const isSubfolder = folder.path.includes('/');
    if (isSubfolder) {
      // For subfolders, show with indentation and parent context
      const pathParts = folder.path.split('/');
      const parentFolder = pathParts[pathParts.length - 2]; // Get parent folder name
      option.textContent = `${indent}📁 ${folder.name} (in ${parentFolder})`;
    } else {
      // For root folders, show with folder icon
      option.textContent = `${indent}📁 ${folder.name}`;
    }
    if (folder.path === selectedPath) {
      option.selected = true;
    }
    selectElement.appendChild(option);
  });
}
export function openSnippetModal(path) {
  // Open the snippet modal
  const modal = document.getElementById('snippetModal');
  if (modal) {
    modal.style.display = 'flex';
    const input = document.getElementById('snippetTextInput');
    if (input) input.value = '';
    const tagsInput = document.getElementById('snippetTagsInput');
    if (tagsInput) tagsInput.value = '';
    const confirmBtn = document.getElementById('createSnippetConfirmBtn');
    if (confirmBtn) confirmBtn.textContent = 'Create';
    // Populate folder dropdown
    const folderSelect = document.getElementById('snippetFolderSelect');
    if (folderSelect && window.sidebarTree) {
      const folders = getAllFolders(window.sidebarTree);
      populateFolderDropdown(folderSelect, folders, path || '');
    }
    if (input) input.focus();
  }
}
export async function openBoardModalInFolder(path) {
  try {
    // Import the board modal function
    const { openNewBoardModal } = await import('../boards.js');
    // Open the board modal with the folder path as parent
    await openNewBoardModal(path);
  } catch (error) {
    console.error('Error opening board modal in folder:', error);
    const { showToast } = await import('../../utils/index.js');
    showToast('Error opening board creation dialog', 'error');
  }
}
export async function deleteFolder(path) {
  const confirmed = await showDeleteConfirmation(path, 'folder');

  if (!confirmed) {
    return;
  }

  try {
    // Delete the folder on disk
    if (window.electronAPI && window.electronAPI.deleteFolderRecursive) {
      await window.electronAPI.deleteFolderRecursive(`snippets/${path}`);
    } else if (window.electronAPI && window.electronAPI.deleteFolder) {
      // fallback if only deleteFolder is available
      await window.electronAPI.deleteFolder(`snippets/${path}`);
    } else {
      showToast('Filesystem API not available', 'error');
      return;
    }

    // Remove from sidebar tree in memory
    function removeFolder(tree, path) {
      for (let i = 0; i < tree.length; i++) {
        if (tree[i].type === 'folder' && tree[i].path === path) {
          return tree.splice(i, 1)[0];
        } else if (tree[i].type === 'folder' && tree[i].children) {
          const found = removeFolder(tree[i].children, path);
          if (found) return found;
        }
      }
      return null;
    }
    removeFolder(window.sidebarTree, path);

    // Refresh sidebar
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer) {
      renderSidebar(window.sidebarTree, foldersContainer);
    }
    showToast('Folder and all contents deleted', 'success');
  } catch (error) {
    showToast('Error deleting folder', 'error');
    console.error('Error deleting folder:', error);
  }
}
// Inline folder creation functions
export function showInlineFolderCreation() {
  const inlineCreation = document.getElementById('inlineFolderCreation');
  if (inlineCreation) {
    inlineCreation.style.display = 'block';
    const input = document.getElementById('newFolderNameInput');
    if (input) {
      input.value = '';
      input.focus();
    }
  }
}
export function hideInlineFolderCreation() {
  const inlineCreation = document.getElementById('inlineFolderCreation');
  if (inlineCreation) {
    inlineCreation.style.display = 'none';
  }
}
export async function createInlineFolder() {
  try {
    const input = document.getElementById('newFolderNameInput');
    if (!input) return;
    const folderName = input.value.trim();
    if (!folderName) {
      showToast('Please enter a folder name', 'error');
      return;
    }
    // Use window.inlineFolderParentPath if set, otherwise use the dropdown from the active modal
    let parentPath = '';
    if (window.inlineFolderParentPath) {
      parentPath = window.inlineFolderParentPath;
    } else {
      // Check which modal is active and use its folder select
      const snippetFolderSelect = document.getElementById(
        'snippetFolderSelect'
      );
      const boardFolderSelect = document.getElementById('boardFolderSelect');
      if (snippetFolderSelect && snippetFolderSelect.offsetParent !== null) {
        // Snippet modal is visible
        parentPath = snippetFolderSelect.value || '';
      } else if (boardFolderSelect && boardFolderSelect.offsetParent !== null) {
        // Board modal is visible
        parentPath = boardFolderSelect.value || '';
      } else {
        // Fallback to snippet folder select
        parentPath = snippetFolderSelect ? snippetFolderSelect.value : '';
      }
    }
    // Determine the folder path based on the parent path
    let folderPath;
    let newFolderPath;
    if (parentPath) {
      folderPath = `snippets/${parentPath}/${folderName}`;
      newFolderPath = `${parentPath}/${folderName}`;
    } else {
      folderPath = `snippets/${folderName}`;
      newFolderPath = folderName;
    }
    try {
      if (window.electronAPI && window.electronAPI.createFolder) {
        await window.electronAPI.createFolder(folderPath);
      } else {
        showToast('Filesystem API not available', 'error');
        return;
      }
    } catch (err) {
      showToast('Folder already exists or cannot be created', 'error');
      return;
    }
    // Add folder to sidebar tree in memory
    if (!window.sidebarTree) window.sidebarTree = [];
    const newFolderEntry = {
      type: 'folder',
      name: folderName,
      path: newFolderPath,
      children: []
    };
    if (parentPath) {
      // Add as subfolder to the parent folder
      const addToFolder = (tree, parentPath) => {
        for (const entry of tree) {
          if (entry.type === 'folder' && entry.path === parentPath) {
            if (!entry.children) entry.children = [];
            entry.children.push(newFolderEntry);
            return true;
          }
          if (entry.children && entry.children.length > 0) {
            if (addToFolder(entry.children, parentPath)) {
              return true;
            }
          }
        }
        return false;
      };
      if (!addToFolder(window.sidebarTree, parentPath)) {
        // If parent folder not found, add to root
        window.sidebarTree.push(newFolderEntry);
      }
    } else {
      // Add to root
      window.sidebarTree.push(newFolderEntry);
    }
    // Refresh the folder dropdown in both snippet and board modals
    const snippetFolderSelect = document.getElementById('snippetFolderSelect');
    const boardFolderSelect = document.getElementById('boardFolderSelect');
    if (window.sidebarTree) {
      const folders = getAllFolders(window.sidebarTree);
      if (snippetFolderSelect) {
        populateFolderDropdown(snippetFolderSelect, folders, newFolderPath);
      }
      if (boardFolderSelect) {
        populateFolderDropdown(boardFolderSelect, folders, newFolderPath);
      }
    }
    // Refresh sidebar
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer) {
      renderSidebar(window.sidebarTree, foldersContainer);
    }
    // Hide the inline creation form
    hideInlineFolderCreation();
    // Clear the parent path after use
    window.inlineFolderParentPath = '';
    showToast(
      `Created folder: ${folderName}${parentPath ? ` in ${parentPath}` : ''}`,
      'success'
    );
  } catch (error) {
    showToast('Error creating folder', 'error');
    console.error('Error creating inline folder:', error);
  }
}
export async function createSnippet() {
  try {
    const textInput = document.getElementById('snippetTextInput');
    const tagsInput = document.getElementById('snippetTagsInput');
    const folderSelect = document.getElementById('snippetFolderSelect');
    if (!textInput || !tagsInput || !folderSelect) {
      showToast('Required form elements not found', 'error');
      return;
    }
    const snippetText = textInput.value.trim();
    const tags = tagsInput.value.trim();
    const selectedFolder = folderSelect.value;
    if (!snippetText) {
      showToast('Please enter snippet text', 'error');
      return;
    }
    // Generate a unique filename
    const timestamp = Date.now();
    const snippetName = `snippet_${timestamp}.json`;
    // Determine the file path
    let snippetPath;
    if (selectedFolder) {
      snippetPath = `snippets/${selectedFolder}/${snippetName}`;
    } else {
      snippetPath = `snippets/${snippetName}`;
    }
    // Create snippet metadata
    const snippetMetadata = {
      id: `snippet_${timestamp}`,
      text: snippetText,
      tags: tags ? tags.split(',').map(tag => tag.trim()) : [],
      created: Date.now(),
      modified: Date.now(),
      title: snippetText.substring(0, 50),
      description: '',
      category: selectedFolder || '',
      version: '1.0'
    };
    // Create the JSON snippet file
    try {
      if (window.electronAPI && window.electronAPI.writeFile) {
        const jsonContent = JSON.stringify(snippetMetadata, null, 2);
        await window.electronAPI.writeFile(snippetPath, jsonContent);
      } else {
        showToast('Filesystem API not available', 'error');
        return;
      }
    } catch (err) {
      showToast('Error creating snippet file', 'error');
      console.error('Error creating snippet file:', err);
      return;
    }
    // Add to AppState
    const snippets = AppState.getSnippets();
    snippets[snippetPath] = snippetMetadata;
    AppState.setSnippets(snippets);
    // Add to sidebar tree
    if (!window.sidebarTree) window.sidebarTree = [];
    const snippetEntry = {
      type: 'snippet',
      name: snippetName.replace('.json', ''),
      path: snippetPath,
      content: snippetMetadata
    };
    if (selectedFolder) {
      // Find the folder in the tree and add the snippet to it
      const addToFolder = (tree, folderPath) => {
        for (const entry of tree) {
          if (entry.type === 'folder' && entry.path === folderPath) {
            if (!entry.children) entry.children = [];
            entry.children.push(snippetEntry);
            return true;
          }
          if (entry.children && entry.children.length > 0) {
            if (addToFolder(entry.children, folderPath)) {
              return true;
            }
          }
        }
        return false;
      };
      if (!addToFolder(window.sidebarTree, selectedFolder)) {
        // If folder not found, add to root
        window.sidebarTree.push(snippetEntry);
      }
    } else {
      // Add to root
      window.sidebarTree.push(snippetEntry);
    }
    // Refresh sidebar
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer) {
      renderSidebar(window.sidebarTree, foldersContainer);
    }
    // Close modal
    closeSnippetModal();
    // Add the snippet to the current board if we're creating from context menu
    try {
      const { addCardToBoard } = await import('../boards.js');
      const boardContainer = document.getElementById('promptBoard');
      if (boardContainer) {
        // Position the card at a reasonable location
        const x = 100;
        const y = 100;
        await addCardToBoard(snippetPath, x, y);
      }
    } catch (error) {
      console.error('Error adding snippet to board:', error);
      // Don't show error toast as the snippet was still created successfully
    }
    showToast(
      `Created snippet: ${snippetName.replace('.json', '')}`,
      'success'
    );
  } catch (error) {
    showToast('Error creating snippet', 'error');
    console.error('Error creating snippet:', error);
  }
}
export async function createFolder() {
  try {
    const input = document.getElementById('folderNameInput');
    if (!input) return;
    const folderName = input.value.trim();
    if (!folderName) {
      showToast('Please enter a folder name', 'error');
      return;
    }
    // Create the directory in the snippets folder
    const folderPath = `snippets/${folderName}`;
    try {
      if (window.electronAPI && window.electronAPI.createFolder) {
        await window.electronAPI.createFolder(folderPath);
      } else {
        showToast('Filesystem API not available', 'error');
        return;
      }
    } catch (err) {
      showToast('Folder already exists or cannot be created', 'error');
      return;
    }
    // Add folder to sidebar tree in memory and refresh
    if (!window.sidebarTree) window.sidebarTree = [];
    window.sidebarTree.push({
      type: 'folder',
      name: folderName,
      path: folderName,
      children: []
    });
    // Refresh sidebar
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer) {
      renderSidebar(window.sidebarTree, foldersContainer);
    }
    // Close modal
    const modal = document.getElementById('folderModal');
    if (modal) modal.style.display = 'none';
    showToast(`Created folder: ${folderName}`, 'success');
  } catch (error) {
    showToast('Error creating folder', 'error');
    console.error('Error creating folder:', error);
  }
}
export function closeFolderModal() {
  const modal = document.getElementById('folderModal');
  if (modal) {
    modal.style.display = 'none';
  }
}
export function closeSnippetModal() {
  const modal = document.getElementById('snippetModal');
  if (modal) {
    modal.style.display = 'none';
  }
}
export function closeEditSnippetModal() {
  const modal = document.getElementById('editSnippetModal');
  if (modal) {
    modal.style.display = 'none';
    // Clear form fields
    const textInput = document.getElementById('editSnippetTextInput');
    if (textInput) textInput.value = '';
    const tagsInput = document.getElementById('editSnippetTagsInput');
    if (tagsInput) tagsInput.value = '';
    const folderSelect = document.getElementById('editSnippetFolderSelect');
    if (folderSelect) folderSelect.innerHTML = '';
    // Hide inline folder creation
    const inlineCreation = document.getElementById('inlineFolderCreationEdit');
    if (inlineCreation) inlineCreation.style.display = 'none';
    // Clear the stored path
    delete modal.dataset.snippetPath;
  }
}
export function openEditSnippetModal(snippet, path) {
  const modal = document.getElementById('editSnippetModal');
  if (modal) {
    modal.style.display = 'flex';
    // Populate text input
    const textInput = document.getElementById('editSnippetTextInput');
    if (textInput) textInput.value = snippet.text || '';
    // Populate tags input
    const tagsInput = document.getElementById('editSnippetTagsInput');
    if (tagsInput)
      tagsInput.value = snippet.tags ? snippet.tags.join(', ') : '';
    // Store the path for saving
    modal.dataset.snippetPath = path;
    // Focus the text input
    if (textInput) textInput.focus();
  }
}

export async function deleteSnippetByPath(snippetPath) {
  try {
    // Preserve the current expanded state of folders
    const currentState = getSidebarState();
    // Delete the file from disk
    if (window.electronAPI && window.electronAPI.rm) {
      await window.electronAPI.rm(`snippets/${snippetPath}`);
    } else {
      showToast('Filesystem API not available', 'error');
      return;
    }
    // Remove from AppState
    const snippets = AppState.getSnippets();
    delete snippets[snippetPath];
    AppState.setSnippets(snippets);
    // Remove from sidebar tree
    function removeSnippetFromTree(tree, path) {
      for (let i = 0; i < tree.length; i++) {
        if (tree[i].type === 'snippet' && tree[i].path === path) {
          return tree.splice(i, 1)[0];
        } else if (tree[i].type === 'folder' && tree[i].children) {
          const found = removeSnippetFromTree(tree[i].children, path);
          if (found) return found;
        }
      }
      return null;
    }
    if (window.sidebarTree) {
      removeSnippetFromTree(window.sidebarTree, snippetPath);
    }
    // Refresh sidebar while preserving folder state
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer && window.sidebarTree) {
      renderSidebar(window.sidebarTree, foldersContainer);
      // Restore the expanded state
      applySidebarState(currentState);
    }
    showToast('Snippet deleted successfully', 'success');
  } catch (error) {
    console.error('Error deleting snippet:', error);
    showToast('Error deleting snippet', 'error');
  }
}
export async function deleteBoardFileImmediate(board, boardPath) {
  try {
    // Check if this is the default board and prevent deletion
    if (board.name === 'Default Board' || board.id === 'board-default') {
      showToast('Cannot delete the default board', 'error');
      return;
    }
    // Preserve the current expanded state of folders
    const currentState = getSidebarState();
    // Delete the board file from disk
    if (window.electronAPI && window.electronAPI.rm) {
      await window.electronAPI.rm(`boards/${boardPath}`);
    } else {
      showToast('Filesystem API not available', 'error');
      return;
    }
    // Remove from AppState
    const boards = AppState.getBoards();
    const updatedBoards = boards.filter(b => b.id !== board.id);
    AppState.setBoards(updatedBoards);
    // If this was the active board, switch to another one
    const activeBoardId = AppState.getActiveBoardId();
    if (activeBoardId === board.id && updatedBoards.length > 0) {
      const { setCurrentBoard } = await import('../boards.js');
      await setCurrentBoard(updatedBoards[0].id);
    }
    // Remove from sidebar tree
    function removeBoardFromTree(tree, path) {
      for (let i = 0; i < tree.length; i++) {
        if (tree[i].type === 'board' && tree[i].path === path) {
          return tree.splice(i, 1)[0];
        } else if (tree[i].type === 'folder' && tree[i].children) {
          const found = removeBoardFromTree(tree[i].children, path);
          if (found) return found;
        }
      }
      return null;
    }
    if (window.sidebarTree) {
      removeBoardFromTree(window.sidebarTree, boardPath);
    }
    // Refresh sidebar while preserving folder state
    const foldersContainer = document.getElementById('foldersContainer');
    if (foldersContainer && window.sidebarTree) {
      renderSidebar(window.sidebarTree, foldersContainer);
      // Restore the expanded state
      applySidebarState(currentState);
    }
    // Update board selector if it exists
    const { renderBoardSelector } = await import('../boards.js');
    renderBoardSelector();
    showToast('Board deleted successfully', 'success');
  } catch (error) {
    console.error('Error deleting board:', error);
    showToast('Error deleting board', 'error');
  }
}
