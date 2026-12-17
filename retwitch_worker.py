import asyncio
from dotenv import load_dotenv

load_dotenv()

from faststream.nats import NatsBroker

from retwitch.handlers import RetwitchEventHandler
from requeue.fstream.consumer import NatsConsumer
from requeue.sender.sender import NatsSender
from retwitch.handlers import Command
from commander.commands import auf
from retwitch import settings
from retwitch.utils import logger_setup
from retwitch.command_registry import CommandRegistry


logger = logger_setup(__name__)


async def main() -> None:
    broker = NatsBroker(settings.NATS_URL)

    sender = NatsSender(subject_name=settings.TWITCH_OUT_SUBJECT, broker=broker)
    command_registry = CommandRegistry()
    retwitch_handler: RetwitchEventHandler = RetwitchEventHandler(
        command_registry=command_registry,
        sender=sender,
        admin='gunlinux',
        command_dir=settings.COMMAND_DIR,
    )
    retwitch_handler.bootstrap_admin_commands()
    commands = [
        Command('ауф', real_runner=auf),
        Command('gunlinAuf', real_runner=auf),
        Command('awoo', real_runner=auf),
        Command('auf', real_runner=auf),
    ]
    for command in commands:
        command_registry.register(command)
    await retwitch_handler.reload_raw_commands(None)

    await NatsConsumer(
        broker=broker,
        worker=retwitch_handler.on_message,
        stream=settings.TWITCH_EVENTS_STREAM,
        consumer=settings.TWITCH_EVENTS_CONSUMER,
        subject=settings.TWITCH_EVENTS_SUBJECT,
    ).consume()


if __name__ == '__main__':
    asyncio.run(main())
