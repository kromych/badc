
data_pack_object_align.x64:	file format elf64-x86-64

Disassembly of section .text:

<sum>:
               	movq	(%rip), %rax            # <addr>
		R_X86_64_PC32	.data+0xffc
               	addq	(%rip), %rax            # <addr>
		R_X86_64_PC32	.data+0x1ffc
               	addq	(%rip), %rax            # <addr>
		R_X86_64_PC32	.data+0x203c
               	addq	(%rip), %rax            # <addr>
		R_X86_64_PC32	.bss-0x4
               	retq

<cache_addr>:
               	leaq	(%rip), %rax            # <addr>
		R_X86_64_PC32	.data+0x1ffc
               	retq
