
over_aligned_block_object_reuses_a_temporary_cell.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	movslq	%edi, %rdi
               	leaq	(%rsp), %rsi
               	xorl	%eax, %eax
               	movq	%rax, (%rsp)
               	movq	%rax, 0x8(%rsp)
               	movq	%rax, 0x10(%rsp)
               	movq	%rax, 0x18(%rsp)
               	movq	%rax, 0x20(%rsp)
               	movq	%rax, 0x28(%rsp)
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movq	%rdi, %rcx
               	sarq	$0x1f, %rcx
               	movl	%edi, %edx
               	xorl	%ecx, %edx
               	subl	%ecx, %edx
               	leal	0x1(%rdi), %ecx
               	movslq	%ecx, %rcx
               	movq	%rcx, %r8
               	sarq	$0x1f, %r8
               	xorl	%r8d, %ecx
               	subl	%r8d, %ecx
               	leal	(%rdx,%rcx), %r8d
               	leal	0x2(%rdi), %ecx
               	movslq	%ecx, %rcx
               	movq	%rcx, %rdx
               	sarq	$0x1f, %rdx
               	xorl	%edx, %ecx
               	subl	%edx, %ecx
               	addl	%ecx, %r8d
               	leal	0x3(%rdi), %ecx
               	movslq	%ecx, %rcx
               	movq	%rcx, %rdx
               	sarq	$0x1f, %rdx
               	xorl	%edx, %ecx
               	subl	%edx, %ecx
               	addl	%r8d, %ecx
               	movl	%edi, %edx
               	shll	$0x2, %edx
               	addl	$0x6, %edx
               	cmpl	%edx, %ecx
               	je	<addr>
               	movl	$0x64, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x64, %edi
               	jle	<addr>
               	leaq	(%rdi,%rdi), %rcx
               	movq	%rcx, (%rsp)
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rsi, %rcx
               	movq	(%rcx), %rdx
               	movq	0x8(%rcx), %rcx
               	orq	%rcx, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	incq	%rax
               	nop
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	incl	%eax
               	addq	$0x48, %rsp
               	retq
