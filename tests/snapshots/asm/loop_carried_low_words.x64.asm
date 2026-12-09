
loop_carried_low_words.x64:	file format elf64-x86-64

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

<zero_extended>:
               	notl	%edi
               	leaq	<rip>, %r8 # <addr>
               	movl	%edi, %eax
               	subq	$0x1, %rdx
               	jb	<addr>
               	incq	%rsi
               	movzbq	-0x1(%rsi), %rcx
               	xorl	%eax, %ecx
               	andq	$0xff, %rcx
               	movl	(%r8,%rcx,4), %ecx
               	shrq	$0x8, %rax
               	xorq	%rcx, %rax
               	subq	$0x1, %rdx
               	jae	<addr>
               	notl	%eax
               	retq

<zero_extended_ref>:
               	subq	$0x18, %rsp
               	notl	%edi
               	leaq	<rip>, %r8 # <addr>
               	movl	%edi, 0x8(%rsp)
               	subq	$0x1, %rdx
               	jb	<addr>
               	movl	0x8(%rsp), %eax
               	incq	%rsi
               	movzbq	-0x1(%rsi), %rcx
               	xorl	%ecx, %eax
               	andq	$0xff, %rax
               	movl	(%r8,%rax,4), %ecx
               	movl	0x8(%rsp), %eax
               	shrq	$0x8, %rax
               	xorl	%eax, %ecx
               	movl	%ecx, 0x8(%rsp)
               	subq	$0x1, %rdx
               	jae	<addr>
               	movl	0x8(%rsp), %eax
               	notl	%eax
               	addq	$0x18, %rsp
               	retq

<sign_extended>:
               	movabsq	$-0x61c8864680b583eb, %rax # imm = 0x9E3779B97F4A7C15
               	imulq	%rdi, %rax
               	xorl	%ecx, %ecx
               	movl	$0x92492493, %r8d       # imm = 0x92492493
               	leaq	<rip>, %r9 # <addr>
               	movslq	%eax, %rax
               	subq	$0x1, %rdx
               	jb	<addr>
               	sarq	$0x3, %rax
               	incq	%rsi
               	movzbq	-0x1(%rsi), %rdi
               	movslq	(%r9,%rdi,4), %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	imulq	%r8, %rdi
               	sarq	$0x22, %rdi
               	movq	%rdi, %r10
               	shrq	$0x3f, %r10
               	addl	%r10d, %edi
               	addl	%edi, %ecx
               	subq	$0x1, %rdx
               	jae	<addr>
               	xorl	%ecx, %eax
               	retq

<sign_extended_ref>:
               	subq	$0x18, %rsp
               	movabsq	$-0x61c8864680b583eb, %rax # imm = 0x9E3779B97F4A7C15
               	imulq	%rdi, %rax
               	movl	%eax, 0x8(%rsp)
               	movl	$0x92492493, %ecx       # imm = 0x92492493
               	leaq	<rip>, %rdi # <addr>
               	movq	$0x0, (%rsp)
               	subq	$0x1, %rdx
               	jb	<addr>
               	movslq	0x8(%rsp), %rax
               	sarq	$0x3, %rax
               	incq	%rsi
               	movzbq	-0x1(%rsi), %r8
               	movl	(%rdi,%r8,4), %r8d
               	xorl	%r8d, %eax
               	movl	%eax, 0x8(%rsp)
               	movq	(%rsp), %r8
               	movslq	0x8(%rsp), %rax
               	imulq	%rcx, %rax
               	sarq	$0x22, %rax
               	movq	%rax, %r9
               	shrq	$0x3f, %r9
               	addq	%r9, %rax
               	addq	%r8, %rax
               	movq	%rax, (%rsp)
               	subq	$0x1, %rdx
               	jae	<addr>
               	movl	0x8(%rsp), %eax
               	movq	(%rsp), %rcx
               	xorl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq

<widened>:
               	shrq	$0x7, %rdi
               	xorl	%eax, %eax
               	subq	$0x1, %rdx
               	jb	<addr>
               	imull	$0x9e3779b1, %edi, %ecx # imm = 0x9E3779B1
               	incq	%rsi
               	movzbq	-0x1(%rsi), %rdi
               	addl	%ecx, %edi
               	movl	%edi, %ecx
               	shrq	$0x5, %rcx
               	addl	%ecx, %eax
               	subq	$0x1, %rdx
               	jae	<addr>
               	xorl	%eax, %edi
               	movq	%rdi, %rax
               	retq

<widened_ref>:
               	subq	$0x18, %rsp
               	shrq	$0x7, %rdi
               	movl	%edi, 0x8(%rsp)
               	movq	$0x0, (%rsp)
               	subq	$0x1, %rdx
               	jb	<addr>
               	movl	0x8(%rsp), %eax
               	imull	$0x9e3779b1, %eax, %eax # imm = 0x9E3779B1
               	incq	%rsi
               	movzbq	-0x1(%rsi), %rcx
               	addl	%ecx, %eax
               	movl	%eax, 0x8(%rsp)
               	movq	(%rsp), %rcx
               	movl	0x8(%rsp), %eax
               	shrq	$0x5, %rax
               	addq	%rcx, %rax
               	movq	%rax, (%rsp)
               	subq	$0x1, %rdx
               	jae	<addr>
               	movl	0x8(%rsp), %eax
               	movq	(%rsp), %rcx
               	xorl	%ecx, %eax
               	addq	$0x18, %rsp
               	retq

<main>:
               	subq	$0x158, %rsp            # imm = 0x158
               	pushq	%r12
               	pushq	%rbx
               	xorl	%esi, %esi
               	movl	$0xedb88320, %edi       # imm = 0xEDB88320
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	xorl	%ecx, %ecx
               	movq	%rsi, %rax
               	movq	%rax, %rdx
               	shrq	%rdx
               	xorq	%rdi, %rdx
               	movq	%rax, %r8
               	shrq	%r8
               	testb	$0x1, %al
               	movq	%r8, %rax
               	cmovneq	%rdx, %rax
               	incl	%ecx
               	nop
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	movl	%eax, (%r9,%rsi,4)
               	xorl	$0x80000000, %eax       # imm = 0x80000000
               	movl	%eax, (%r10,%rsi,4)
               	incq	%rsi
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x100, %esi            # imm = 0x100
               	jb	<addr>
               	xorl	%eax, %eax
               	imull	$0x25, %eax, %edx
               	addl	$0xb, %edx
               	andl	$0xff, %edx
               	movb	%dl, 0x30(%rsp,%rax)
               	leal	0x1(%rax), %edx
               	imull	$0x25, %edx, %edx
               	addl	$0xb, %edx
               	andl	$0xff, %edx
               	movb	%dl, 0x31(%rsp,%rax)
               	leal	0x2(%rax), %edx
               	imull	$0x25, %edx, %edx
               	addl	$0xb, %edx
               	andl	$0xff, %edx
               	movb	%dl, 0x32(%rsp,%rax)
               	leal	0x3(%rax), %edx
               	imull	$0x25, %edx, %edx
               	addl	$0xb, %edx
               	andl	$0xff, %edx
               	movb	%dl, 0x33(%rsp,%rax)
               	addq	$0x4, %rax
               	nopw	(%rax,%rax)
               	cmpl	$0x12c, %eax            # imm = 0x12C
               	jl	<addr>
               	leaq	0x18(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	0x10(%rcx), %r10
               	movq	%r10, 0x10(%rax)
               	xorl	%ebx, %ebx
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x12c, %edx            # imm = 0x12C
               	callq	<addr>
               	movq	%rax, %r12
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x12c, %edx            # imm = 0x12C
               	callq	<addr>
               	cmpl	%eax, %r12d
               	jne	<addr>
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	nop
               	cmpl	%eax, %r12d
               	jne	<addr>
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x12c, %edx            # imm = 0x12C
               	callq	<addr>
               	movq	%rax, %r12
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x12c, %edx            # imm = 0x12C
               	callq	<addr>
               	cmpl	%eax, %r12d
               	jne	<addr>
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %r12
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	xorl	%edx, %edx
               	nopl	(%rax)
               	callq	<addr>
               	cmpl	%eax, %r12d
               	jne	<addr>
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x12c, %edx            # imm = 0x12C
               	callq	<addr>
               	movq	%rax, %r12
               	movq	0x18(%rsp,%rbx,8), %rdi
               	leaq	0x30(%rsp), %rsi
               	movl	$0x12c, %edx            # imm = 0x12C
               	callq	<addr>
               	cmpl	%eax, %r12d
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0x3, %ebx
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	leal	0xd(%rbx), %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	leal	0xa(%rbx), %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	leal	0x7(%rbx), %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	leal	0x4(%rbx), %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
               	leal	0x1(%rbx), %eax
               	popq	%rbx
               	popq	%r12
               	addq	$0x158, %rsp            # imm = 0x158
               	retq
