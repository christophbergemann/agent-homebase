import { Module } from "@nestjs/common";
import { AgentRuntimeModule } from "@playspawn-games/agent-runtime-base";

@Module({
  imports: [AgentRuntimeModule.forRoot({})],
})
export class AppModule {}
