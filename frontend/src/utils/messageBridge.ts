import { message as staticMessage } from 'antd';
import type { MessageInstance } from 'antd/es/message/interface';

let activeMessage: MessageInstance | null = null;

export function setMessageInstance(instance: MessageInstance) {
  activeMessage = instance;
}

export const appMessage = {
  success: (content: string) => (activeMessage ? activeMessage.success(content) : staticMessage.success(content)),
  error: (content: string) => (activeMessage ? activeMessage.error(content) : staticMessage.error(content)),
  warning: (content: string) => (activeMessage ? activeMessage.warning(content) : staticMessage.warning(content)),
  info: (content: string) => (activeMessage ? activeMessage.info(content) : staticMessage.info(content)),
};
