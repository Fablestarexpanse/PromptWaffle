# Assistant

The **Assistant** is a chat with a language model that runs on your own computer, or on another one on your network. It writes comic scripts, revises a page, checks a page's picture against its script, and runs tasks on the board's prompt. It changes nothing in your library by itself: you look at what it wrote and press the button that uses it.

PromptWaffle does not start a model server. Start one first, such as LM Studio or Ollama, and load a model in it.

## Turning it on

1. Press **Assistant** in the toolbar, and tick **LLM assist** in its panel (or **Use a language model** in **⋯ ▸ Settings…**). Off, PromptWaffle contacts no model server at all.
2. Open the settings (the gear in the panel, or **⋯ ▸ Settings…**). PromptWaffle looks at LM Studio and Ollama on this computer, and at every server you add under **Add a server** with a name and an address (anything with an OpenAI-style API, such as llama.cpp; for example `http://192.168.1.20:1234/v1`). **Look again** asks them all again.
3. Each server that answers lists its models. Press **Use** beside one to talk to it. LM Studio also says what each model can do: **tools**, **sees pictures**, how long a conversation it holds (**up to 128k**), and whether it is **loaded** now.

The light on the **Assistant** button is green when the chosen server answers and red when it does not. A server on this computer is checked every ten seconds; a server on another computer only while the Assistant panel is open, and its light is grey while the panel is closed.

## Settings

- **Let the model think first**: for a reasoning model. Ticked, the model can think before it writes; unticked, it is asked to answer at once, which is much faster.
- **Temperature**: 0 to 2. Empty leaves it to the server.
- **API key**: only if the server asks for one. Type it and press **Save key**. It is kept in your system's credential store (Windows Credential Manager, macOS Keychain) for that server only, never in the data folder, and it is sent only over https or to this computer. **Remove key** forgets it.
- **Free the graphics card**: ticked, LM Studio or Ollama is asked to unload the model as soon as it has finished an answer, and again each time you press **Generate**, so ComfyUI has the graphics card to itself. The next question to the model loads it again. If the model server does not answer within a few seconds, the picture is made anyway. **Unload now** does it at once, and waits up to a minute for a big model to leave.
- **Tasks**: **Open tasks folder** opens `assistant/tasks` in your data folder. Each text file there is a task: the first line is its name, the rest is what the model is told. Edit them or add your own. A file named `comic-script.md` replaces the built-in rules for writing a script.

## Using it

- **A new comic**: under **Cast**, tick the library characters the story is about; working in a comic, a note written for a character in a page's **Cast** (an outfit, a look for that scene) is given to the Assistant as that character's description on that page; Working in a comic, the Assistant is given that comic's look from **Style Lab** and writes to suit it; on the Prompts board the model picks a style, which becomes the new comic's look in Style Lab, to change there. Then describe the comic: who, where, what happens, how many pages. The script is checked, and a script the checker refuses is sent back to the model to fix. Nothing is added to your library until you press **Review and import**, look over the pages, and press **Create comic**. To put the pages into the comic that is open instead, choose it under **Put it in** and pick, for each page, where it goes or the page it replaces. With a comic open, the Assistant is told its pages and writes a `Place:` line on each page (for example `Place: replaces Page 1 — Cover`), so asking it to redo the cover replaces the cover. A cover comes as one splash panel with `Title:`, `Subtitle:` and `Credits:` lettering, and it never makes up names for the credits.
- **Revise the open page** (in the **Task** list): in the Comic view, rewrites the open page's script with the same number of panels. Words that name another page ("on page 2…" with page 4 open) stop with a note to open that page first.
- **Check the page's render (vision model)**: sends the open page's picture and script to a model that can see pictures. The model first describes the picture without the script, then compares that description with the script, so it reports what is drawn rather than what the script says. It lists what does not match (a missing panel or character, wrong lettering) and changes nothing. Two passes take about twice as long.
- **Show it the page** (beside **Send**, in the Comic view): sends the picture on screen in Page, Edit or Lettering (the render you have open, not only the preferred one) with your message, so a model that can see pictures looks at the page. Say what you want, for example "look at the page and fix anything that does not match the prompt": it lists what is off, then gives the page back with its shots rewritten so the next render gets them right, with **Apply to page**. It ticks itself when your message says look, picture, image, render or drawn; untick it to write a new comic. A model that cannot see pictures says so. The model's thinking is never shown, only its answer.
- **Tasks on the prompt**, such as **Improve the prompt**: they read the open board's prompt, and **Add as card** puts the answer on the board. With LLM assist on, each card has an Assistant button that runs a task on that card alone; **Replace card text** changes the card (not its snippet), and Ctrl+Z puts it back.

**Comic** at the top of the panel says which comic the Assistant works in: it sees that comic's pages, puts new pages there and keeps its chat with it. Choosing another comic opens it in the Comic view; **None (Prompts board)** goes back to the Prompts board. It cannot be changed while an answer is being written.

**Each comic keeps its own chat.** In the Comic view the conversation is saved with the open comic (in its `comics/assistant-chat.json`), so after closing the app, or after the model server stops, opening that comic brings the chat back, and the model is sent it again with your next question: it remembers the pages it already wrote. Switching comics shows that comic's chat; the Prompts board has its own, kept only while the app is open. **New chat** starts afresh; in a comic the chat you leave is kept under **Earlier chats** (above the conversation, with its first words and how many messages), and choosing one opens it again, keeping the one shown in its place. Changing the **Task** starts a new chat the same way. Earlier chats are kept in the comic's `comics/assistant-chats` folder. The bin beside an earlier chat deletes it: it goes to the comic's trash, and **Start ▸ Trash** puts it back. Switching comics while an answer is being written stops that answer.

**Resend** sends your last message again: its answer (or what went wrong) is taken off and a new one is written in its place. Use it after a failed request or for another try at the same question.

**Stop** ends an answer at once. A long answer is read to the end however long it takes, as long as the model keeps writing; a model that says nothing for ten minutes is given up on.

Your words, and the page or prompt you work on, go only to the server you chose. See also [Comic Pages](Comic-Pages) and [ComfyUI](ComfyUI).
