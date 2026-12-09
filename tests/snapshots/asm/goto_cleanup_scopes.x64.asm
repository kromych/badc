
goto_cleanup_scopes.x64:	file format elf64-x86-64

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

<exits>:
               	xorl	%edx, %edx
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, %rcx
               	jmp	<addr>
               	incl	%ecx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	nopl	(%rax)
               	testl	%edi, %edi
               	je	<addr>
               	cmpl	$0x1, %edi
               	je	<addr>
               	cmpl	$0x2, %edi
               	jne	<addr>
               	nopw	(%rax,%rax)
               	testl	%ecx, %ecx
               	jne	<addr>
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x64, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	%dl, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x63, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	$0x0, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x62, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	$0x0, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x61, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	$0x0, (%rax,%rsi)
               	jmp	<addr>
               	cmpl	$0x3, %edi
               	je	<addr>
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x64, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	$0x0, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x63, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	$0x0, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x2e, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	$0x0, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x62, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	$0x0, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	leal	0x1(%rsi), %r8d
               	movl	%r8d, <rip> # <addr>
               	movb	$0x61, (%rax,%rsi)
               	movslq	<rip>, %rsi # <addr>
               	movb	$0x0, (%rax,%rsi)
               	nop
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x64, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x63, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x62, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x61, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movl	$0x1, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x64, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x63, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x62, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x61, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	leaq	<rip>, %rcx # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x7c, (%rcx,%rax)
               	movslq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movb	%al, (%rcx,%rdx)
               	retq
               	leaq	<rip>, %rax # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x64, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x63, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x62, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x61, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	jmp	<addr>

<computed>:
               	testl	%edi, %edi
               	je	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rax # <addr>
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x62, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	$0x0, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x61, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	$0x0, (%rax,%rdx)
               	jmpq	*%rcx
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x7c, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	retq
               	leaq	<rip>, %rax # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x21, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	retq
               	leaq	-<rip>, %rcx # <addr>
               	jmp	<addr>

<dispatch>:
               	subq	$0x28, %rsp
               	xorl	%ecx, %ecx
               	leaq	0x8(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	<rip>, %rax
               	movq	%rcx, %rsi
               	jmpq	*%rax
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %r9d
               	movl	%r9d, <rip> # <addr>
               	movb	$0x78, (%rdx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	%cl, (%rdx,%rax)
               	leaq	0x1(%rsi), %r9
               	movzbq	0x1(%r8,%rsi), %rax
               	movq	0x8(%rsp,%rax,8), %rax
               	movq	%r9, %rsi
               	jmpq	*%rax
               	leaq	<rip>, %rax # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x7c, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x61, (%rax,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	$0x0, (%rax,%rcx)
               	addq	$0x28, %rsp
               	retq

<main>:
               	pushq	%rax
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	movl	<rip>, %edx # <addr>
               	cmpl	$0x1, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%edx, %edx
               	movq	%rcx, %rdx
               	cmovneq	%rax, %rdx
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%ecx, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x2, %eax
               	sete	%al
               	movzbq	%al, %rax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	%ecx, <rip> # <addr>
               	movq	%rcx, %rax
               	movq	%rcx, %rdx
               	jmp	<addr>
               	incl	%eax
               	nopl	(%rax)
               	cmpl	$0x3, %eax
               	jge	<addr>
               	movl	$0x1, <rip> # <addr>
               	incl	%edx
               	cmpl	$0x2, %eax
               	jge	<addr>
               	movl	%ecx, <rip> # <addr>
               	movl	<rip>, %esi # <addr>
               	incl	%esi
               	movl	%esi, <rip> # <addr>
               	jmp	<addr>
               	movl	%ecx, <rip> # <addr>
               	movl	<rip>, %esi # <addr>
               	incl	%esi
               	movl	%esi, <rip> # <addr>
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x3, %edx
               	setne	%cl
               	movzbq	%cl, %rcx
               	addl	%eax, %ecx
               	xorl	%eax, %eax
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x3, %eax
               	sete	%al
               	movzbq	%al, %rax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x1, %eax
               	sete	%al
               	movzbq	%al, %rax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	movsbq	(%rsi,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rsi,%rax), %rcx
               	nopl	(%rax)
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rbx # <addr>
               	movsbq	(%rbx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movsbq	(%rbx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rbx,%rax), %rcx
               	nop
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rbx # <addr>
               	movsbq	(%rbx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movl	$0x2, %edi
               	callq	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movsbq	(%rbx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rbx,%rax), %rcx
               	nop
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movl	$0x3, %edi
               	callq	<addr>
               	cmpl	$0x1, %eax
               	sete	%al
               	movzbq	%al, %rax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	movl	%eax, <rip> # <addr>
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%eax, %eax
               	movsbq	(%rsi,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rsi,%rax), %rcx
               	nopw	(%rax,%rax)
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rbx # <addr>
               	movsbq	(%rbx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movl	$0x4, %edi
               	callq	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movsbq	(%rbx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rbx,%rax), %rcx
               	nop
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rsi
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %esi
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x63, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x62, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x61, (%rcx,%rax)
               	movslq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movb	%al, (%rcx,%rdx)
               	leaq	<rip>, %rdx # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x7c, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rcx)
               	leaq	<rip>, %rsi # <addr>
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rdx
               	movsbq	(%rsi,%rax), %rax
               	cmpl	%eax, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x64, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x63, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x62, (%rcx,%rax)
               	movslq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movb	%al, (%rcx,%rdx)
               	leaq	<rip>, %rdx # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x61, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x7c, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rcx)
               	leaq	<rip>, %rsi # <addr>
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	nop
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rdx
               	movsbq	(%rsi,%rax), %rax
               	cmpl	%eax, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x79, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x7c, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x78, (%rcx,%rax)
               	movslq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movb	%al, (%rcx,%rdx)
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movsbq	(%rsi,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rdi
               	nopl	(%rax,%rax)
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rsi,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rsi
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %esi
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x61, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x61, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	leaq	<rip>, %rdx # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %ecx
               	movl	%ecx, <rip> # <addr>
               	movb	$0x61, (%rdx,%rax)
               	movslq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	movb	%al, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x7c, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rcx)
               	leaq	<rip>, %rsi # <addr>
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rdx
               	movsbq	(%rsi,%rax), %rax
               	cmpl	%eax, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movb	%al, <rip> # <addr>
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x61, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	%al, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x7c, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	%al, (%rcx,%rdx)
               	leaq	<rip>, %rdx # <addr>
               	jmp	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	nopw	(%rax,%rax)
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rsi
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %esi
               	sete	%dl
               	movzbq	%dl, %rdx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%edx, %edx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x2d, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x62, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	$0x0, (%rcx,%rax)
               	movslq	<rip>, %rax # <addr>
               	leal	0x1(%rax), %edx
               	movl	%edx, <rip> # <addr>
               	movb	$0x7c, (%rcx,%rax)
               	movslq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movb	%al, (%rcx,%rdx)
               	leaq	<rip>, %rdx # <addr>
               	jmp	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rbx # <addr>
               	movsbq	(%rbx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	movl	$0x1, %edi
               	callq	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movsbq	(%rbx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rbx,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rbx # <addr>
               	movsbq	(%rbx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	xorl	%edi, %edi
               	movl	%edi, <rip> # <addr>
               	movb	%dil, <rip> # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movsbq	(%rbx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rbx,%rax), %rcx
               	nopw	(%rax,%rax)
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rbx # <addr>
               	movsbq	(%rbx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	$0x0, <rip> # <addr>
               	movb	$0x0, <rip> # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movsbq	(%rbx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	(%rdx,%rax), %rsi
               	cmpl	%esi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rbx,%rax), %rcx
               	nopw	(%rax,%rax)
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movsbq	(%rcx,%rax), %rcx
               	movsbq	(%rdx,%rax), %rax
               	cmpl	%eax, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	xorl	%ebx, %ebx
               	movl	%ebx, <rip> # <addr>
               	movb	%bl, <rip> # <addr>
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x5, %ebx
               	jge	<addr>
               	xorl	%r12d, %r12d
               	movl	%r12d, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	$0x1, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ebx, %ebx
               	jne	<addr>
               	movl	%r12d, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	imull	$0x64, %eax, %eax
               	addl	%r12d, %eax
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx,%rbx,4), %ecx
               	cmpl	%ecx, %eax
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%eax, %eax
               	nopl	(%rax,%rax)
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	<rip>, %eax # <addr>
               	leaq	<rip>, %rcx # <addr>
               	movl	(%rcx,%rbx,4), %ecx
               	cmpl	%ecx, %eax
               	sete	%al
               	movzbq	%al, %rax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	testl	%eax, %eax
               	jne	<addr>
               	nopw	%cs:(%rax,%rax)
               	nop
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x1, %r13d
               	movl	%r12d, <rip> # <addr>
               	movl	%r13d, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %r14
               	cmpl	$0x1, %ebx
               	jne	<addr>
               	testq	%r14, %r14
               	je	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x0, <rip> # <addr>
               	movq	%r13, %r12
               	jmp	<addr>
               	movl	$0x10, %edi
               	callq	<addr>
               	movq	%rax, %rdi
               	cmpl	$0x2, %ebx
               	jne	<addr>
               	nop
               	testq	%rdi, %rdi
               	je	<addr>
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	nopl	(%rax,%rax)
               	testq	%r14, %r14
               	je	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x0, <rip> # <addr>
               	movq	%r13, %r12
               	jmp	<addr>
               	movl	$0x2, %r12d
               	testq	%rdi, %rdi
               	je	<addr>
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	nopl	(%rax)
               	testq	%r14, %r14
               	je	<addr>
               	movq	%r14, %rdi
               	callq	<addr>
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x0, <rip> # <addr>
               	movl	$0x8, %edi
               	nopl	(%rax)
               	callq	<addr>
               	movq	%rax, %rdi
               	callq	<addr>
               	cmpl	$0x3, %ebx
               	je	<addr>
               	movl	$0x3, %r12d
               	nopl	(%rax)
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x9, %eax
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %eax # <addr>
               	incl	%eax
               	movl	%eax, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r11
               	retq
               	callq	<addr>
               	ud2
               	callq	<addr>
               	ud2
               	callq	<addr>
               	ud2
               	callq	<addr>
               	ud2
