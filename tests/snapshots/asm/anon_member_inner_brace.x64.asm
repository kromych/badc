
anon_member_inner_brace.x64:	file format elf64-x86-64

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
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpb	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x8, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpb	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpb	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x2, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	<rip>, %eax # <addr>
               	jne	<addr>
               	movsbq	<rip>, %rax # <addr>
               	movsbq	<rip>, %rcx # <addr>
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	xorl	%eax, %eax
               	retq
