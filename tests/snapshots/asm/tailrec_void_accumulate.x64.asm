
tailrec_void_accumulate.x64:	file format elf64-x86-64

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
               	movl	$0x64, %eax
               	movq	<rip>, %rcx # <addr>
               	addq	%rax, %rcx
               	movq	%rcx, <rip> # <addr>
               	decq	%rax
               	nopl	(%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	movl	$0x1, %ecx
               	movq	<rip>, %rdx # <addr>
               	cmpq	$0x13ba, %rdx           # imm = 0x13BA
               	cmovneq	%rcx, %rax
               	retq
