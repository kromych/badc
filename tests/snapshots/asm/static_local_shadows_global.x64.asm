
static_local_shadows_global.x64:	file format elf64-x86-64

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
               	cmpl	$0x4d2, <rip> # imm = 0x4D2
                                                # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movl	<rip>, %ecx # <addr>
               	leal	0x1(%rcx), %eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x11d7, %ecx           # imm = 0x11D7
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	leal	0x1(%rax), %ecx
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x11d8, %eax           # imm = 0x11D8
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0x4d2, <rip> # imm = 0x4D2
                                                # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	xorl	%eax, %eax
               	retq
