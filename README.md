# midichat

`midichat` is a command-line application that allows a large language model (LLM) to interact with MIDI devices. It acts as a bridge, enabling the LLM to play musical notes and read user input from a MIDI keyboard.

## Features

- Play musical events (notes and rests) on a MIDI device.
- Read MIDI events from a connected keyboard.
- Collapse played notes into chords.
- Exposes a tool server for LLMs to interact with MIDI devices.

## Usage

1.  **Configure your MIDI ports:**

    Create a `config.toml` file in the same directory as the `midichat` executable with the following content:

    ```toml
    [midi]
    output_port = "Your MIDI Output Port Name"
    input_port = "Your MIDI Input Port Name"
    ```

    Replace `"Your MIDI Output Port Name"` and `"Your MIDI Input Port Name"` with the actual names of your MIDI devices.
    The server will only start if the specified MIDI input and output ports are correctly configured.

2.  **Run the application:**

    ```bash
    cargo run
    ```

## How it works

`midichat` starts a tool server that an LLM can connect to. The server exposes the following tools:

-   `play_events`: Plays a sequence of musical events on the MIDI output device.
-   `fetch_collapsed_events`: Fetches MIDI events from the MIDI input device, collapses them into chords, and returns them to the LLM.

This allows for a natural interaction where a user can ask an LLM to play music, and the LLM can use `midichat` to fulfill the request. The LLM can also be aware of the user's input from a MIDI keyboard.
