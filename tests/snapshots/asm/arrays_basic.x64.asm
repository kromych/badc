
arrays_basic.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	movabsq	$0xa00000000, %rax      # imm = 0xA00000000
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x1e00000014, %rax     # imm = 0x1E00000014
               	movq	%rax, <rip> # <addr>
               	movl	$0x28, <rip> # <addr>
               	movw	$0x6968, <rip> # imm = 0x6968
                                                # <addr>
               	movb	$0x0, <rip> # <addr>
               	xorl	%eax, %eax
               	retq
