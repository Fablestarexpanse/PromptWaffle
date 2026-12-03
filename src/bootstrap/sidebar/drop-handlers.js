import { AppState } from '../../state/appState.js';
import { showToast } from '../../utils/index.js';
import { loadInitialData } from '../load-initial-data.js';
import {
  applySidebarState,
  getSidebarState,
  renderSidebar
} from '../sidebar.js';

// Handler functions for folder actions and drag-and-drop
export async function handleSnippetDrop(data, targetFolderPath) {
  try {
    if (!data || !data.path) {
      console.error('Invalid drag data for snippet drop:', data);
      return;
    }
    // Log the value of data.path at the start

    // Normalize all paths to use forward slashes
    const normalize = p => p.replace(/\\/g, '/');
    // Handle the case where data.path might already include 'snippets/'
    let normalizedPath = normalize(data.path);
    if (normalizedPath.startsWith('snippets/')) {
      normalizedPath = normalizedPath.substring(9); // Remove 'snippets/' prefix
    }
    const oldPath = `snippets/${normalizedPath}`;
    const fileName = normalizedPath.split('/').pop();
    const currentFolder = normalizedPath.includes('/')
      ? normalizedPath.split('/').slice(0, -1).join('/')
      : '';
    const newFolderPath = targetFolderPath
      ? `snippets/${targetFolderPath}`
      : 'snippets';
    const newPath = targetFolderPath
      ? `${newFolderPath}/${fileName}`
      : `snippets/${fileName}`;
    // Only return early if the paths are actually the same (after normalization)
    if (normalize(oldPath) === normalize(newPath)) {
      return;
    }
    // Prevent moving a snippet into itself or a subpath of itself
    if (newPath.startsWith(`${oldPath}/`)) {
      showToast('Cannot move snippet into itself or its subpath', 'error');
      return;
    }
    // Ensure the target folder exists
    if (window.electronAPI && window.electronAPI.createFolder) {
      await window.electronAPI.createFolder(newFolderPath);
    }
    // Check if the source file exists before trying to move it
    if (window.electronAPI && window.electronAPI.exists) {
      const fileExists = await window.electronAPI.exists(oldPath);
      // Also check what files exist in the snippets directory and subdirectories
      try {
        const snippetsFiles = await window.electronAPI.listFiles('snippets');
        // Check if the file exists in any subdirectory
        let fileFound = false;
        for (const item of snippetsFiles) {
          if (item.isDirectory) {
            try {
              const subFiles = await window.electronAPI.listFiles(
                `snippets/${item.name}`
              );
              const fileName = normalizedPath.split('/').pop();
              if (subFiles.some(f => f.name === fileName)) {
                fileFound = true;
                break;
              }
            } catch (subError) {
              // Ignore subdirectory errors during file existence check
            }
          }
        }
        if (!fileExists && !fileFound) {
          throw new Error(`Source file does not exist: ${oldPath}`);
        }
      } catch (listError) {
        if (!fileExists) {
          throw new Error(`Source file does not exist: ${oldPath}`);
        }
      }
    }
    await window.electronAPI.rename(oldPath, newPath);
    // Verify the file was moved successfully
    if (window.electronAPI && window.electronAPI.exists) {
      const oldFileExists = await window.electronAPI.exists(oldPath);
      const newFileExists = await window.electronAPI.exists(newPath);
      if (oldFileExists) {
        console.warn('[MoveSnippet] Warning: Old file still exists after move');
      }
      if (!newFileExists) {
        throw new Error(`New file does not exist after move: ${newPath}`);
      }
    }
    // Update the snippet in AppState to reflect the new path
    const snippets = AppState.getSnippets();
    const oldSnippetKey = Object.keys(snippets).find(
      key => normalize(key) === oldPath
    );
    if (oldSnippetKey) {
      const snippetData = snippets[oldSnippetKey];
      delete snippets[oldSnippetKey];
      snippets[newPath] = snippetData;
      AppState.setSnippets(snippets);
    }
    // Update all board card references to the new snippet path
    const boards = AppState.getBoards();
    let updated = false;
    for (const board of boards) {
      if (Array.isArray(board.cards)) {
        for (const card of board.cards) {
          // Log every card's path
          if (normalize(card.snippetPath) === normalizedPath) {
            card.snippetPath =
              (targetFolderPath ? `${targetFolderPath}/` : '') + fileName;
            updated = true;
          }
        }
      }
    }
    if (updated) {
      const { saveApplicationState } = await import('../state.js');
      await saveApplicationState();
    }
    // Update the sidebar tree to reflect the move
    if (window.sidebarTree) {
      // Preserve expanded/collapsed state
      const currentState = getSidebarState();
      const { loadInitialData } = await import('../load-initial-data.js');
      const initialData = await loadInitialData();
      const foldersContainer = document.getElementById('foldersContainer');
      if (foldersContainer && initialData && initialData.sidebarTree) {
        renderSidebar(initialData.sidebarTree, foldersContainer);
        // Restore expanded/collapsed state
        applySidebarState(currentState);
      }
    }
    const { showToast } = await import('../../utils/index.js');
    showToast('Snippet moved successfully!', 'success');
  } catch (error) {
    console.error('Error moving snippet:', error);
    const { showToast } = await import('../../utils/index.js');
    showToast('Failed to move snippet', 'error');
  }
}
export async function handleBoardDrop(data, targetFolderPath) {
  try {
    if (!data || !data.path) {
      console.error('Invalid drag data for board drop:', data);
      return;
    }
    // Normalize all paths to use forward slashes
    const normalize = p => p.replace(/\\/g, '/');
    // Handle the case where data.path might already include 'snippets/'
    let normalizedPath = normalize(data.path);
    if (normalizedPath.startsWith('snippets/')) {
      normalizedPath = normalizedPath.substring(9); // Remove 'snippets/' prefix
    }
    const oldPath = `snippets/${normalizedPath}`;
    const fileName = normalizedPath.split('/').pop();
    const currentFolder = normalizedPath.includes('/')
      ? normalizedPath.split('/').slice(0, -1).join('/')
      : '';
    const newFolderPath = targetFolderPath
      ? `snippets/${targetFolderPath}`
      : 'snippets';
    const newPath = targetFolderPath
      ? `${newFolderPath}/${fileName}`
      : `snippets/${fileName}`;
    // Only return early if the paths are actually the same (after normalization)
    if (normalize(oldPath) === normalize(newPath)) {
      return;
    }
    // Prevent moving a board into itself or a subpath of itself
    if (newPath.startsWith(`${oldPath}/`)) {
      showToast('Cannot move board into itself or its subpath', 'error');
      return;
    }
    // Ensure the target folder exists
    if (
      targetFolderPath &&
      window.electronAPI &&
      window.electronAPI.createFolder
    ) {
      await window.electronAPI.createFolder(newFolderPath);
    }
    // Move the board file
    await window.electronAPI.rename(oldPath, newPath);
    // Update the board's path in the boards array
    const boards = AppState.getBoards();
    const board = boards.find(b => b.name === data.board.name);
    if (board) {
      // Update the board's file path reference
      board.filePath = newPath;
    }
    // Reload sidebar tree from disk to reflect the changes
    if (window.sidebarTree) {
      // Preserve expanded/collapsed state
      const currentState = getSidebarState();
      const { loadInitialData } = await import('../load-initial-data.js');
      const initialData = await loadInitialData();
      const foldersContainer = document.getElementById('foldersContainer');
      if (foldersContainer && initialData && initialData.sidebarTree) {
        renderSidebar(initialData.sidebarTree, foldersContainer);
        // Restore expanded/collapsed state
        applySidebarState(currentState);
      }
    }
    showToast(`Board "${data.board.name}" moved successfully`, 'success');
  } catch (error) {
    console.error('Error moving board:', error);
    showToast('Error moving board', 'error');
  }
}
export async function handleFolderDrop(sourcePath, targetPath) {
  try {
    if (!sourcePath || sourcePath === targetPath) return;
    // Prevent moving a folder into itself or its descendants
    if (targetPath === sourcePath || targetPath.startsWith(`${sourcePath}/`)) {
      showToast('Cannot move a folder into itself or its subfolders', 'error');
      return;
    }
    const folderName = sourcePath.split('/').pop();
    const oldFolderPath = `snippets/${sourcePath}`;
    const newFolderPath = targetPath
      ? `snippets/${targetPath}/${folderName}`
      : `snippets/${folderName}`;
    if (window.electronAPI && window.electronAPI.rename) {
      await window.electronAPI.rename(oldFolderPath, newFolderPath);
    } else {
      showToast('Filesystem API not available', 'error');
      return;
    }
    // Update all board card snippet paths that reference snippets in the moved folder
    const boards = AppState.getBoards();
    let updated = false;
    const normalize = p => p.replace(/\\/g, '/');
    for (const board of boards) {
      if (Array.isArray(board.cards)) {
        for (const card of board.cards) {
          if (card.snippetPath) {
            const normalizedSnippetPath = normalize(card.snippetPath);
            const oldFolderPrefix = normalize(`${sourcePath}/`);
            // Check if this card's snippet is in the moved folder
            if (normalizedSnippetPath.startsWith(oldFolderPrefix)) {
              // Calculate the new path
              const snippetName = normalizedSnippetPath.substring(
                oldFolderPrefix.length
              );
              const newSnippetPath = targetPath
                ? `${targetPath}/${folderName}/${snippetName}`
                : `${folderName}/${snippetName}`;
              card.snippetPath = newSnippetPath;
              updated = true;
            }
          }
        }
      }
    }
    if (updated) {
      // Save the updated boards
      const { saveApplicationState } = await import('../state.js');
      await saveApplicationState();
      // Re-render the current board to show the updated snippet paths
      const { renderBoard } = await import('../boards.js');
      await renderBoard();
    }
    // Reload sidebar tree from disk to ensure only the selected folder is moved
    if (window.sidebarTree) {
      // Preserve expanded/collapsed state
      const currentState = getSidebarState();
      const { loadInitialData } = await import('../load-initial-data.js');
      const initialData = await loadInitialData();
      const foldersContainer = document.getElementById('foldersContainer');
      if (foldersContainer && initialData && initialData.sidebarTree) {
        renderSidebar(initialData.sidebarTree, foldersContainer);
        // Restore expanded/collapsed state
        applySidebarState(currentState);
      }
    }
    showToast('Folder moved successfully', 'success');
  } catch (error) {
    showToast('Error moving folder', 'error');
    console.error('Error moving folder:', error);
  }
}
