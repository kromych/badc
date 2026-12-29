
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
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rax # <addr>
               	jmp	<addr>
               	incl	%ecx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	testl	%edi, %edi
               	je	<addr>
               	nop
               	cmpl	$0x1, %edi
               	je	<addr>
               	cmpl	$0x2, %edi
               	jne	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x64, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	$0x0, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x63, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	$0x0, (%rax,%rdx)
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
               	jmp	<addr>
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %edi
               	je	<addr>
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x64, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	$0x0, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x63, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	$0x0, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x2e, (%rax,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	$0x0, (%rax,%rdx)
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
               	movq	%rcx, %rsi
               	jmpq	*<rip>
               	movslq	<rip>, %rax # <addr>
               	leal	%cs:0x1(%rax), %r9d
               	movl	%r9d, <rip> # <addr>
               	movb	$0x78, (%rdx,%rax)
               	movslq	<rip>, %rax # <addr>
               	movb	%cl, (%rdx,%rax)
               	leaq	0x1(%rsi), %r9
               	movzbq	0x1(%r8,%rsi), %rax
               	movq	%r9, %rsi
               	jmpq	*0x8(%rsp,%rax,8)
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
               	subq	$0x40, %rsp
               	pushq	%rbx
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x1, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x0, <rip> # <addr>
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
               	movl	%eax, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %edx # <addr>
               	incl	%edx
               	movl	%edx, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edx, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x3, <rip> # <addr>
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %edx # <addr>
               	incl	%edx
               	movl	%edx, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edx, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	movl	%eax, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %edx # <addr>
               	incl	%edx
               	movl	%edx, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edx, <rip> # <addr>
               	movq	%rax, %rdi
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
               	addl	$0x1, <rip> # <addr>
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
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movb	%al, <rip> # <addr>
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x63, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	%al, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x62, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	%al, (%rcx,%rdx)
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
               	leaq	<rip>, %rsi # <addr>
               	movsbq	(%rcx,%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rcx,%rax), %rdx
               	testq	%rdx, %rdx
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
               	movb	$0x64, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	%al, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x63, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	%al, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	leal	0x1(%rdx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x62, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	%al, (%rcx,%rdx)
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
               	leaq	<rip>, %rsi # <addr>
               	movsbq	(%rcx,%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rcx,%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movsbq	(%rdx,%rax), %rcx
               	movsbq	(%rsi,%rax), %rax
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
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movb	%al, <rip> # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x79, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x7c, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x78, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rcx)
               	leaq	<rip>, %rsi # <addr>
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movsbq	%cs:(%rsi,%rax), %rdi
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
               	movb	$0x61, (%rcx,%rdx)
               	movslq	<rip>, %rdx # <addr>
               	movb	%al, (%rcx,%rdx)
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
               	leaq	<rip>, %rsi # <addr>
               	movsbq	(%rcx,%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rsi,%rax), %rdi
               	cmpl	%edi, %edx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rcx,%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movsbq	(%rdx,%rax), %rcx
               	movsbq	(%rsi,%rax), %rax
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
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movb	%al, <rip> # <addr>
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
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rdx # <addr>
               	movsbq	(%rdx,%rax), %rcx
               	movsbq	(%rsi,%rax), %rax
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
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movb	%al, <rip> # <addr>
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x2d, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	movb	%al, (%rdx,%rcx)
               	movslq	<rip>, %rcx # <addr>
               	leal	0x1(%rcx), %esi
               	movl	%esi, <rip> # <addr>
               	movb	$0x62, (%rdx,%rcx)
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
               	movsbq	%cs:(%rsi,%rax), %rdi
               	cmpl	%edi, %ecx
               	jne	<addr>
               	incq	%rax
               	movsbq	(%rdx,%rax), %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	<rip>, %rbx # <addr>
               	movsbq	(%rbx,%rax), %rcx
               	movsbq	(%rsi,%rax), %rax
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
               	movsbq	%cs:(%rdx,%rax), %rsi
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
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movb	%al, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r9 # <addr>
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x5, %eax
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movl	%ecx, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	$0x1, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	%ecx, <rip> # <addr>
               	movq	%rcx, %rdx
               	imull	$0x64, <rip>, %esi # <addr>
               	addl	%esi, %edx
               	cmpl	(%rdi,%rax,4), %edx
               	jne	<addr>
               	movl	<rip>, %ecx # <addr>
               	cmpl	(%r9,%rax,4), %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	<rip>, %edx # <addr>
               	incl	%edx
               	movl	%edx, <rip> # <addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edx, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x1, %edx
               	movl	$0x0, <rip> # <addr>
               	nopl	(%rax)
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edx, <rip> # <addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	%cs:0x30(%rsp), %rsi
               	cmpl	$0x1, %eax
               	jne	<addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x0, <rip> # <addr>
               	jmp	<addr>
               	leaq	0x20(%rsp), %r8
               	cmpl	$0x2, %eax
               	jne	<addr>
               	testq	%r8, %r8
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x0, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x2, %edx
               	testq	%r8, %r8
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	nopl	(%rax)
               	testq	%rsi, %rsi
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x0, <rip> # <addr>
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0x3, %edx
               	jmp	<addr>
               	cmpl	$0x9, <rip> # <addr>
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
               	addq	$0x40, %rsp
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	callq	<addr>
               	ud2
               	callq	<addr>
               	ud2
               	callq	<addr>
               	ud2
               	callq	<addr>
               	ud2
               	callq	<addr>
               	ud2
