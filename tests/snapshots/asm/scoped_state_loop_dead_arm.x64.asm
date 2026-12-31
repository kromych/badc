
scoped_state_loop_dead_arm.x64:	file format elf64-x86-64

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

<work>:
               	addq	%rdi, <rip> # <addr>
               	retq

<main>:
               	xorl	%ecx, %ecx
               	movl	$0x3, %eax
               	movq	<rip>, %rsi # <addr>
               	movq	%rcx, %rdx
               	testl	%eax, %eax
               	je	<addr>
               	addq	%rsi, <rip> # <addr>
               	incq	%rdx
               	cmpl	$0x2, %eax
               	jb	<addr>
               	cmpl	$0x3, %eax
               	jb	<addr>
               	cmpq	<rip>, %rsi # <addr>
               	jne	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rcx, %rax
               	cmpq	$0x1, %rdx
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpq	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	xorl	%eax, %eax
               	retq
