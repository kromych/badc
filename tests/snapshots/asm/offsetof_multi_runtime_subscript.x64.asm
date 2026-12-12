
offsetof_multi_runtime_subscript.x64:	file format elf64-x86-64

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
               	xorl	%eax, %eax
               	imull	$0x7, %eax, %ecx
               	movl	%ecx, %edx
               	shll	%edx
               	leal	0x2(%rdx), %edi
               	imull	$0xe, %eax, %edx
               	leal	0x2(%rdx), %esi
               	cmpl	%edi, %esi
               	jne	<addr>
               	leal	0x1(%rcx), %edi
               	shll	%edi
               	addl	$0x2, %edi
               	addl	$0x2, %esi
               	cmpl	%edi, %esi
               	jne	<addr>
               	leal	0x2(%rcx), %esi
               	shll	%esi
               	addl	$0x2, %esi
               	leal	0x4(%rdx), %edi
               	addl	$0x2, %edi
               	nopl	(%rax,%rax)
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0x3(%rcx), %esi
               	shll	%esi
               	addl	$0x2, %esi
               	leal	0x6(%rdx), %edi
               	addl	$0x2, %edi
               	cmpl	%esi, %edi
               	jne	<addr>
               	leal	0x4(%rcx), %esi
               	shll	%esi
               	addl	$0x2, %esi
               	addl	$0x8, %edx
               	addl	$0x2, %edx
               	cmpl	%esi, %edx
               	jne	<addr>
               	addl	$0x5, %ecx
               	shll	%ecx
               	leal	0x2(%rcx), %edx
               	imull	$0xe, %eax, %ecx
               	leal	0xa(%rcx), %esi
               	addl	$0x2, %esi
               	cmpl	%edx, %esi
               	jne	<addr>
               	imull	$0x7, %eax, %edx
               	addl	$0x6, %edx
               	shll	%edx
               	addl	$0x2, %edx
               	addl	$0xc, %ecx
               	addl	$0x2, %ecx
               	nop
               	cmpl	%edx, %ecx
               	jne	<addr>
               	incl	%eax
               	cmpl	$0x5, %eax
               	jl	<addr>
               	xorl	%r10d, %r10d
               	xorl	%eax, %eax
               	leal	(%r10,%r10,2), %esi
               	imull	$0x18, %r10d, %edi
               	leal	(%rsi,%rax), %ecx
               	shll	%ecx
               	movl	%ecx, %edx
               	shll	$0x2, %edx
               	leal	0x48(%rdx), %r8d
               	movl	%eax, %edx
               	shll	$0x3, %edx
               	addl	%edi, %edx
               	leal	0x48(%rdx), %r9d
               	nopl	(%rax)
               	cmpl	%r8d, %r9d
               	jne	<addr>
               	incl	%ecx
               	shll	$0x2, %ecx
               	addl	$0x48, %ecx
               	addl	$0x4, %edx
               	addl	$0x48, %edx
               	cmpl	%ecx, %edx
               	jne	<addr>
               	incl	%eax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	incl	%r10d
               	cmpl	$0x4, %r10d
               	jl	<addr>
               	xorl	%eax, %eax
               	imull	$0x18, %eax, %ecx
               	leal	0x50(%rcx), %esi
               	imull	$0x6, %eax, %edx
               	movl	%edx, %edi
               	shll	$0x2, %edi
               	addl	$0x50, %edi
               	cmpl	%edi, %esi
               	jne	<addr>
               	addl	$0x4, %ecx
               	leal	0x50(%rcx), %esi
               	leal	0x1(%rdx), %ecx
               	shll	$0x2, %ecx
               	addl	$0x50, %ecx
               	nopl	(%rax)
               	cmpl	%ecx, %esi
               	jne	<addr>
               	incl	%eax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	xorl	%r10d, %r10d
               	xorl	%eax, %eax
               	imull	$0x34, %r10d, %esi
               	leal	0xac(%rsi), %ecx
               	leal	(%rax,%rax,2), %edx
               	movl	%edx, %edi
               	shll	$0x2, %edi
               	leal	(%rcx,%rdi), %r8d
               	imull	$0xc, %eax, %edi
               	addl	%esi, %edi
               	leal	0xac(%rdi), %r9d
               	cmpl	%r8d, %r9d
               	jne	<addr>
               	leal	0x1(%rdx), %r8d
               	shll	$0x2, %r8d
               	addl	%ecx, %r8d
               	addl	$0x4, %edi
               	addl	$0xac, %edi
               	cmpl	%r8d, %edi
               	jne	<addr>
               	addl	$0x2, %edx
               	shll	$0x2, %edx
               	addl	%ecx, %edx
               	imull	$0xc, %eax, %edi
               	addl	%esi, %edi
               	addl	$0x8, %edi
               	addl	$0xac, %edi
               	cmpl	%edx, %edi
               	jne	<addr>
               	incl	%eax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	incl	%r10d
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %r10d
               	jl	<addr>
               	xorl	%eax, %eax
               	retq
               	movl	$0x6, %eax
               	retq
               	movl	$0x5, %eax
               	retq
               	movl	$0x2, %eax
               	retq
               	movl	$0x1, %eax
               	retq
