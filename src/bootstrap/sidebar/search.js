import { AppState } from '../../state/appState.js';

export function sortEntries(entries) {
  if (!entries) return [];
  const sortConfig = AppState.getSortConfig();
  entries.sort((a, b) => {
    // "Cut Snippets" folder always comes first
    if (a.name === 'Cut Snippets') return -1;
    if (b.name === 'Cut Snippets') return 1;
    // Folders always come before files
    if (a.type === 'folder' && b.type !== 'folder') return -1;
    if (a.type !== 'folder' && b.type === 'folder') return 1;
    // Boards come before snippets
    if (a.type === 'board' && b.type === 'snippet') return -1;
    if (a.type === 'snippet' && b.type === 'board') return 1;
    // Primary sort based on user's choice
    const aValue = a.name;
    const bValue = b.name;
    // Note: Advanced sorting by date is removed for now for simplicity with the new model
    // It can be added back by ensuring the main process provides stat details
    if (aValue < bValue) {
      return sortConfig.direction === 'asc' ? -1 : 1;
    }
    if (aValue > bValue) {
      return sortConfig.direction === 'asc' ? 1 : -1;
    }
    return 0;
  });
  return entries;
}
function snippetMatchesSearch(snippet) {
  try {
    if (!snippet || typeof snippet !== 'object') {
      console.error(
        'Invalid snippet provided to snippetMatchesSearch:',
        snippet
      );
      return false;
    }
    const currentSearchTerm = AppState.getCurrentSearchTerm();
    if (!currentSearchTerm) {
      return true; // No search term means show all snippets
    }

    // Search in tags safely
    const tagsMatch =
      Array.isArray(snippet.tags) &&
      snippet.tags.some(tag => {
        const tagMatch =
          typeof tag === 'string' &&
          tag.toLowerCase().includes(currentSearchTerm);

        if (tagMatch) {
        }
        return tagMatch;
      });
    // Also search in snippet text for better usability
    const textMatch =
      typeof snippet.text === 'string' &&
      snippet.text.toLowerCase().includes(currentSearchTerm);
    const result = tagsMatch || textMatch;

    return result;
  } catch (error) {
    console.error('Error checking snippet search match:', error);
    return false;
  }
}
function boardMatchesSearch(board) {
  try {
    if (!board || typeof board !== 'object') {
      console.error('Invalid board provided to boardMatchesSearch:', board);
      return false;
    }
    const currentSearchTerm = AppState.getCurrentSearchTerm();
    if (!currentSearchTerm) {
      return true; // No search term means show all boards
    }
    // Search in board name safely
    const nameMatch =
      typeof board.name === 'string' &&
      board.name.toLowerCase().includes(currentSearchTerm);
    // Search in board tags safely
    const tagsMatch =
      Array.isArray(board.tags) && board.tags.length > 0
        ? board.tags.some(
            tag =>
              typeof tag === 'string' &&
              tag.toLowerCase().includes(currentSearchTerm)
          )
        : false;
    return nameMatch || tagsMatch;
  } catch (error) {
    console.error('Error checking board search match:', error);
    return false;
  }
}
export function filterTreeBySearch(tree) {
  const currentSearchTerm = AppState.getCurrentSearchTerm();
  if (!currentSearchTerm) {
    return tree; // No search term, return original tree
  }
  const filteredTree = [];
  for (const entry of tree) {
    if (entry.type === 'snippet') {
      const snippets = AppState.getSnippets();
      const normalizedPath = entry.path.replace(/\\/g, '/');
      const snippetContent = snippets[normalizedPath];
      if (snippetContent && snippetMatchesSearch(snippetContent)) {
        filteredTree.push(entry);
      }
    } else if (entry.type === 'board') {
      // Check if board matches search (by name)
      if (boardMatchesSearch(entry.content)) {
        filteredTree.push(entry);
      }
    } else if (entry.type === 'folder') {
      // For folders, check if any children match
      const filteredChildren = filterTreeBySearch(entry.children || []);
      if (filteredChildren.length > 0) {
        // Include folder if it has matching children
        filteredTree.push({
          ...entry,
          children: filteredChildren
        });
      }
    }
  }
  return filteredTree;
}
