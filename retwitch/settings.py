import os


class _NatsURLNotConfiguredError(RuntimeError):
    def __init__(self) -> None:
        super().__init__('NATS_URL is not configured — set it in .env or environment')


# fstream

_nats_url = os.environ.get('NATS_URL')
if not _nats_url:
    raise _NatsURLNotConfiguredError
NATS_URL: str = _nats_url

# Retwitch
RECLIENT_ID: str = os.environ.get('RECLIENT_ID', '')
RECLIENT_SECRET: str = os.environ.get('RECLIENT_SECRET', '')
REOWNER_ID: str = os.environ.get('REOWNER_ID', '')
REBOT_ID: str = os.environ.get('REBOT_ID', '')
TOKEN_FILE: str = os.environ.get('TOKEN_FILE', 'tokens.json')
CHANNEL_TOKEN_FILE: str = os.environ.get('CHANNEL_TOKEN_FILE', 'channels_tokens.json')

# paths
COMMAND_DIR: str = os.environ.get('COMMAND_DIR', './commands/')
scripts_path: str = 'local_events/scripts/'


# NATS streams, subjects and consumers
TWITCH_EVENTS_STREAM = 'TWITCH_EVENTS'
TWITCH_EVENTS_SUBJECT = 'twitch.events'
TWITCH_EVENTS_CONSUMER = 'twitch-worker'
LOCAL_EVENTS_CONSUMER = 'local-client'
TWITCH_OUT_STREAM = 'TWITCH_OUT'
TWITCH_OUT_SUBJECT = 'twitch.out'
TWITCH_OUT_CONSUMER = 'twitch-sender'
