
sroa_const_index_local_array.x64:	file format elf64-x86-64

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

<rounds>:
               	pushq	%rbx
               	movq	(%rdi), %rax
               	movq	0x8(%rdi), %rcx
               	movq	0x10(%rdi), %rdx
               	movq	0x18(%rdi), %r8
               	movq	0x20(%rdi), %r9
               	movq	0x28(%rdi), %r10
               	movq	0x30(%rdi), %r11
               	movq	0x38(%rdi), %rdi
               	subl	$0x1, %esi
               	jl	<addr>
               	movq	%rdi, %rbx
               	shlq	%rbx
               	addq	%r11, %rbx
               	shlq	%r11
               	addq	%r10, %r11
               	shlq	%r10
               	addq	%r9, %r10
               	shlq	%r9
               	addq	%r8, %r9
               	shlq	%r8
               	addq	%rdx, %r8
               	shlq	%rdx
               	addq	%rcx, %rdx
               	shlq	%rcx
               	addq	%rax, %rcx
               	shlq	%rax
               	xorq	%rdi, %rax
               	movq	%rbx, %rdi
               	subl	$0x1, %esi
               	jge	<addr>
               	addq	%rcx, %rax
               	addq	%rdx, %rax
               	addq	%r8, %rax
               	addq	%r9, %rax
               	addq	%r10, %rax
               	addq	%r11, %rax
               	addq	%rdi, %rax
               	popq	%rbx
               	retq

<main>:
               	xorl	%eax, %eax
               	retq
