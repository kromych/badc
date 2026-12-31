
calls_that_end_an_arm.x64:	file format elf64-x86-64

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

<sc>:
               	leal	(%rdi,%rdi,2), %eax
               	movsbq	%al, %rax
               	retq

<uc>:
               	leal	(%rdi,%rdi,4), %eax
               	andl	$0xff, %eax
               	retq

<sh>:
               	imull	$0x3e8, %edi, %eax      # imm = 0x3E8
               	movswq	%ax, %rax
               	retq

<in>:
               	imull	$0x7, %edi, %eax
               	retq

<ll>:
               	movabsq	$0x174876e807, %rax     # imm = 0x174876E807
               	imulq	%rdi, %rax
               	retq

<fl>:
               	vdivss	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<db>:
               	vdivsd	<rip>, %xmm0, %xmm0 # <addr>
               	retq

<to_sc>:
               	pushq	%rax
               	testl	%edi, %edi
               	je	<addr>
               	movq	%rsi, %rdi
               	popq	%r11
               	jmp	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	movsbq	%al, %rax
               	popq	%r11
               	retq

<to_uc>:
               	pushq	%rax
               	testl	%edi, %edi
               	je	<addr>
               	movq	%rsi, %rdi
               	popq	%r11
               	jmp	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	movsbq	%al, %rax
               	andl	$0xff, %eax
               	popq	%r11
               	retq

<to_in>:
               	pushq	%rax
               	testl	%edi, %edi
               	jne	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	movsbq	%al, %rax
               	popq	%r11
               	retq
               	cmpl	$0x1, %edi
               	jne	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	movswq	%ax, %rax
               	jmp	<addr>
               	cmpl	$0x2, %edi
               	jne	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	jmp	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	andl	$0xff, %eax
               	jmp	<addr>

<to_un>:
               	pushq	%rax
               	testl	%edi, %edi
               	je	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	popq	%r11
               	retq
               	movq	%rsi, %rdi
               	callq	<addr>
               	movswq	%ax, %rax
               	jmp	<addr>

<to_ll>:
               	pushq	%rax
               	movslq	%esi, %rsi
               	testl	%edi, %edi
               	jne	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	popq	%r11
               	retq
               	cmpl	$0x1, %edi
               	jne	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	jmp	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	movl	%eax, %eax
               	jmp	<addr>

<to_db>:
               	pushq	%rax
               	testl	%edi, %edi
               	je	<addr>
               	cvtss2sd	%xmm0, %xmm0
               	popq	%r11
               	jmp	<addr>
               	callq	<addr>
               	cvtss2sd	%xmm0, %xmm0
               	popq	%r11
               	retq

<to_fl>:
               	pushq	%rax
               	testl	%edi, %edi
               	je	<addr>
               	popq	%r11
               	jmp	<addr>
               	cvtss2sd	%xmm0, %xmm0
               	callq	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	popq	%r11
               	retq

<set>:
               	subq	$0x18, %rsp
               	movq	$-0x1, %rax
               	cmpl	$0x2, %edi
               	jl	<addr>
               	cmpl	$0x3, %edi
               	jl	<addr>
               	cmpl	$0x3, %edi
               	je	<addr>
               	addq	$0x18, %rsp
               	retq
               	movq	%rsi, %rdi
               	callq	<addr>
               	movsbq	%al, %rax
               	jmp	<addr>
               	movq	%rsi, %rdi
               	callq	<addr>
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	jmp	<addr>
               	cmpl	$0x1, %edi
               	jl	<addr>
               	movl	<rip>, %r10d # <addr>
               	movq	%r10, 0x8(%rsp)
               	movq	%rsi, (%rsp)
               	movq	%rsi, %rdi
               	callq	<addr>
               	movq	(%rsp), %rsi
               	movq	%rax, %r10
               	movq	0x8(%rsp), %rax
               	addl	%r10d, %eax
               	movl	%eax, <rip> # <addr>
               	leal	0x1(%rsi), %edi
               	addq	$0x18, %rsp
               	jmp	<addr>
               	movq	%rsi, %rdi
               	addq	$0x18, %rsp
               	jmp	<addr>

<local>:
               	subq	$0x28, %rsp
               	movl	%esi, 0x8(%rsp)
               	leal	0x1(%rsi), %ecx
               	movl	%ecx, 0xc(%rsp)
               	leal	0x2(%rsi), %ecx
               	movl	%ecx, 0x10(%rsp)
               	leal	0x3(%rsi), %ecx
               	movl	%ecx, 0x14(%rsp)
               	leaq	-<rip>, %rcx # <addr>
               	movq	%rcx, 0x18(%rsp)
               	testl	%edi, %edi
               	je	<addr>
               	movq	%rsi, %rcx
               	andq	$0x3, %rcx
               	movl	0x8(%rsp,%rcx,4), %edi
               	movq	0x18(%rsp), %rax
               	callq	*%rax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x3, %ecx
               	andq	$0x3, %rsi
               	subq	%rsi, %rcx
               	movl	0x8(%rsp,%rcx,4), %eax
               	jmp	<addr>

<even>:
               	testl	%edi, %edi
               	je	<addr>
               	decl	%edi
               	jmp	<addr>
               	movl	$0x1, %eax
               	retq

<odd>:
               	testl	%edi, %edi
               	je	<addr>
               	decl	%edi
               	jmp	<addr>
               	xorl	%eax, %eax
               	retq

<power>:
               	testl	%edi, %edi
               	je	<addr>
               	subq	$0x18, %rsp
               	decl	%edi
               	movsd	%xmm0, 0x8(%rsp)
               	callq	<addr>
               	movapd	%xmm0, %xmm1
               	movsd	0x8(%rsp), %xmm0
               	mulsd	%xmm1, %xmm0
               	addq	$0x18, %rsp
               	retq
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	movq	%rax, %xmm0
               	retq

<main>:
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0x39, 0x48(%rsp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %rbp
               	jmp	<addr>
               	addl	%eax, %ebp
               	incq	%rbx
               	cmpl	$0x5, %ebx
               	jge	<addr>
               	movl	0x48(%rsp), %esi
               	movq	%rbx, %rdi
               	callq	<addr>
               	movsbq	%al, %r14
               	movl	0x48(%rsp), %esi
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, %r15
               	andq	$0xff, %r15
               	movl	0x48(%rsp), %esi
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r13
               	movl	0x48(%rsp), %esi
               	movq	%rbx, %rdi
               	callq	<addr>
               	movl	%eax, %r12d
               	movl	0x48(%rsp), %esi
               	movq	%rbx, %rdi
               	callq	<addr>
               	movq	%rax, 0x38(%rsp)
               	movl	0x48(%rsp), %esi
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %r10
               	movq	%r10, %cs:0x30(%rsp)
               	movl	0x48(%rsp), %esi
               	movq	%rbx, %rdi
               	callq	<addr>
               	movslq	%eax, %rcx
               	movslq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%rbx, %rsi
               	shlq	$0x6, %rsi
               	addq	%rsi, %rax
               	cmpq	(%rax), %r14
               	setne	%sil
               	movzbq	%sil, %rsi
               	addl	%ebp, %esi
               	cmpq	0x8(%rax), %r15
               	setne	%dil
               	movzbq	%dil, %rdi
               	addl	%edi, %esi
               	cmpq	0x10(%rax), %r13
               	setne	%dil
               	movzbq	%dil, %rdi
               	addl	%edi, %esi
               	cmpq	0x18(%rax), %r12
               	setne	%dil
               	movzbq	%dil, %rdi
               	addl	%edi, %esi
               	movq	0x38(%rsp), %r10
               	cmpq	0x20(%rax), %r10
               	setne	%dil
               	movzbq	%dil, %rdi
               	addl	%edi, %esi
               	movq	0x30(%rsp), %r10
               	cmpq	0x28(%rax), %r10
               	setne	%dil
               	movzbq	%dil, %rdi
               	addl	%edi, %esi
               	cmpq	0x30(%rax), %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	addl	%esi, %ecx
               	cmpq	0x38(%rax), %rdx
               	setne	%al
               	movzbq	%al, %rax
               	leal	(%rcx,%rax), %ebp
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	nopw	%cs:(%rax,%rax)
               	nopw	%cs:(%rax,%rax)
               	nop
               	ucomisd	<rip>, %xmm0 # <addr>
               	movl	$0x1, %eax
               	jp	<addr>
               	jne	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbx, %rdi
               	callq	<addr>
               	ucomiss	<rip>, %xmm0 # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	jmp	<addr>
               	movl	$0x3e8, %edi            # imm = 0x3E8
               	callq	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	$0x3e8, %edi            # imm = 0x3E8
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	leal	(%rbp,%rax), %ebx
               	movsd	<rip>, %xmm0 # <addr>
               	movl	$0x7, %edi
               	callq	<addr>
               	ucomisd	<rip>, %xmm0 # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rax
               	addl	%ebx, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x28, %rsp
               	retq
               	movl	$0x1, %eax
               	jmp	<addr>
