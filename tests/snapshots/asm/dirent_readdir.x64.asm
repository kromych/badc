
dirent_readdir.x64:	file format elf64-x86-64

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
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	leaq	<rip>, %rdi
               	callq	<addr>
               	movq	%rax, %r14
               	testq	%r14, %r14
               	jne	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	jmp	<addr>
               	incl	%ebp
               	leaq	0x13(%rax), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rbx
               	movq	%r14, %rdi
               	callq	<addr>
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	cmpl	$0x2, %ebp
               	jle	<addr>
               	testq	%rbx, %rbx
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movl	$0x2, %eax
               	jmp	<addr>
