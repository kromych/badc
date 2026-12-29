
tests_of_a_count_around_its_step.x64:	file format elf64-x86-64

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

<narrow_before>:
               	xorl	%eax, %eax
               	subl	$0x1, %edi
               	jl	<addr>
               	leal	(%rax,%rax,2), %eax
               	addq	$0x4, %rsi
               	addl	-0x4(%rsi), %eax
               	subl	$0x1, %edi
               	jge	<addr>
               	addl	%edi, %eax
               	retq

<narrow_until>:
               	xorl	%eax, %eax
               	leal	(%rax,%rax,2), %eax
               	addq	$0x4, %rsi
               	addl	-0x4(%rsi), %eax
               	subl	$0x1, %edi
               	jge	<addr>
               	addl	%edi, %eax
               	retq

<narrow_sign>:
               	xorl	%eax, %eax
               	subl	$0x1, %edi
               	js	<addr>
               	leal	(%rax,%rax,2), %eax
               	addq	$0x4, %rsi
               	addl	-0x4(%rsi), %eax
               	subl	$0x1, %edi
               	jns	<addr>
               	addl	%edi, %eax
               	retq

<narrow_kept>:
               	xorl	%eax, %eax
               	leal	-0x1(%rdi), %ecx
               	testl	%edi, %edi
               	jle	<addr>
               	leal	(%rax,%rax,2), %eax
               	addq	$0x4, %rsi
               	addl	-0x4(%rsi), %eax
               	addl	%edi, %eax
               	movq	%rcx, %rdi
               	leal	-0x1(%rdi), %ecx
               	testl	%edi, %edi
               	jg	<addr>
               	addl	%edi, %eax
               	retq

<narrow_once>:
               	leal	-0x1(%rdi), %eax
               	cmpl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	jb	<addr>
               	movl	$0x1, %ecx
               	movl	$0x2, %edx
               	testl	%eax, %eax
               	movq	%rdx, %rax
               	cmovlq	%rcx, %rax
               	retq
               	movl	$0x3, %ecx
               	movl	$0x4, %edx
               	testl	%eax, %eax
               	movq	%rdx, %rax
               	cmovlq	%rcx, %rax
               	retq

<narrow_is_right>:
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movslq	%edi, %r13
               	movq	%rsi, %r15
               	xorl	%r14d, %r14d
               	testl	%r13d, %r13d
               	cmovgq	%r13, %r14
               	xorl	%eax, %eax
               	movq	%rax, %rbp
               	movq	%rax, %rbx
               	cmpl	%r14d, %eax
               	jae	<addr>
               	leal	(%rbx,%rbx,2), %edx
               	movl	(%r15,%rax,4), %ecx
               	leal	(%rdx,%rcx), %ebx
               	leal	(%rbp,%rbp,2), %edx
               	addl	%edx, %ecx
               	movl	%r14d, %edx
               	subl	%eax, %edx
               	leal	(%rcx,%rdx), %ebp
               	incq	%rax
               	cmpl	%r14d, %eax
               	jb	<addr>
               	movq	$-0x1, %r12
               	leaq	-0x1(%r13), %rax
               	testl	%r13d, %r13d
               	cmovleq	%rax, %r12
               	movq	%r13, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	leal	(%rbx,%r12), %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movq	%r13, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	testl	%r13d, %r13d
               	cmovleq	%r13, %rcx
               	addl	%ebp, %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movq	%r13, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	leal	(%rbx,%rbx,2), %ecx
               	addl	(%r15,%r14,4), %ecx
               	addl	%r12d, %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movq	%r13, %rdi
               	callq	<addr>
               	testl	%r13d, %r13d
               	jle	<addr>
               	movl	$0x4, %ecx
               	cmpl	%ecx, %eax
               	sete	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	leal	-0x1(%r13), %ecx
               	movl	$0x1, %edx
               	movl	$0x2, %esi
               	testl	%ecx, %ecx
               	movq	%rsi, %rcx
               	cmovlq	%rdx, %rcx
               	jmp	<addr>

<wide_before>:
               	xorl	%eax, %eax
               	subq	$0x1, %rdi
               	jl	<addr>
               	leal	(%rax,%rax,2), %eax
               	addq	$0x4, %rsi
               	addl	-0x4(%rsi), %eax
               	subq	$0x1, %rdi
               	jge	<addr>
               	addl	%edi, %eax
               	retq

<wide_until>:
               	xorl	%eax, %eax
               	leal	(%rax,%rax,2), %eax
               	addq	$0x4, %rsi
               	addl	-0x4(%rsi), %eax
               	subq	$0x1, %rdi
               	jge	<addr>
               	addl	%edi, %eax
               	retq

<wide_sign>:
               	xorl	%eax, %eax
               	subq	$0x1, %rdi
               	js	<addr>
               	leal	(%rax,%rax,2), %eax
               	addq	$0x4, %rsi
               	addl	-0x4(%rsi), %eax
               	subq	$0x1, %rdi
               	jns	<addr>
               	addl	%edi, %eax
               	retq

<wide_kept>:
               	xorl	%eax, %eax
               	leaq	-0x1(%rdi), %rcx
               	testq	%rdi, %rdi
               	jle	<addr>
               	leal	%cs:(%rax,%rax,2), %eax
               	addq	$0x4, %rsi
               	addl	-0x4(%rsi), %eax
               	addl	%edi, %eax
               	movq	%rcx, %rdi
               	leaq	-0x1(%rdi), %rcx
               	testq	%rdi, %rdi
               	jg	<addr>
               	addl	%edi, %eax
               	retq

<wide_once>:
               	leaq	-0x1(%rdi), %rax
               	movabsq	$0x7fffffffffffffff, %r11 # imm = 0x7FFFFFFFFFFFFFFF
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	jb	<addr>
               	movl	$0x1, %ecx
               	movl	$0x2, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovlq	%rcx, %rax
               	retq
               	movl	$0x3, %ecx
               	movl	$0x4, %edx
               	testq	%rax, %rax
               	movq	%rdx, %rax
               	cmovlq	%rcx, %rax
               	retq

<wide_is_right>:
               	pushq	%rax
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %r13
               	movq	%rsi, %r15
               	xorl	%r14d, %r14d
               	testq	%r13, %r13
               	cmovgq	%r13, %r14
               	xorl	%eax, %eax
               	movq	%rax, %rbp
               	movq	%rax, %rbx
               	cmpl	%r14d, %eax
               	jae	<addr>
               	leal	(%rbx,%rbx,2), %edx
               	movl	(%r15,%rax,4), %ecx
               	leal	(%rdx,%rcx), %ebx
               	leal	(%rbp,%rbp,2), %edx
               	addl	%edx, %ecx
               	movl	%r14d, %edx
               	subl	%eax, %edx
               	leal	(%rcx,%rdx), %ebp
               	incq	%rax
               	cmpl	%r14d, %eax
               	jb	<addr>
               	movq	$-0x1, %r12
               	leaq	-0x1(%r13), %rax
               	testq	%r13, %r13
               	cmovleq	%rax, %r12
               	movq	%r13, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	leal	(%rbx,%r12), %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movq	%r13, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	testq	%r13, %r13
               	cmovleq	%r13, %rcx
               	addl	%ebp, %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movq	%r13, %rdi
               	movq	%r15, %rsi
               	callq	<addr>
               	leal	(%rbx,%rbx,2), %ecx
               	movl	%r14d, %edx
               	addl	(%r15,%rdx,4), %ecx
               	addl	%r12d, %ecx
               	cmpl	%ecx, %eax
               	je	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	movq	%r13, %rdi
               	callq	<addr>
               	testq	%r13, %r13
               	jle	<addr>
               	movl	$0x4, %ecx
               	cmpl	%ecx, %eax
               	sete	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	popq	%r11
               	retq
               	leaq	-0x1(%r13), %rcx
               	movl	$0x1, %edx
               	movl	$0x2, %esi
               	testq	%rcx, %rcx
               	movq	%rsi, %rcx
               	cmovlq	%rdx, %rcx
               	jmp	<addr>

<main>:
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %rdx      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rdx      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rdx      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpmulld	<rip>, %ymm0, %ymm1
               	vpaddd	<rip>, %ymm1, %ymm1
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm1, (%rdx)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0x140, %rax            # imm = 0x140
               	jne	<addr>
               	vzeroupper
               	movq	$-0x3, %rbp
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rbx
               	cmpl	%ebp, %eax
               	jge	<addr>
               	leal	(%rbx,%rbx,2), %ecx
               	leaq	<rip>, %rdx # <addr>
               	movl	%ecx, %ebx
               	addl	(%rdx,%rax,4), %ebx
               	incq	%rax
               	cmpl	%ebp, %eax
               	jl	<addr>
               	movl	$0xffffffff, %r14d      # imm = 0xFFFFFFFF
               	leaq	-0x1(%rbp), %rax
               	testl	%ebp, %ebp
               	cmovleq	%rax, %r14
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	leal	(%rbx,%r14), %ecx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	leal	(%rbx,%r14), %ecx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	incq	%rbp
               	nopw	(%rax,%rax)
               	cmpl	$0x46, %ebp
               	jl	<addr>
               	movq	$-0x80000000, %rdi      # imm = 0x80000000
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movq	$-0x7fffffff, %rdi      # imm = 0x80000001
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movabsq	$-0x8000000000000000, %rdi # imm = 0x8000000000000000
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movabsq	$-0x7fffffffffffffff, %rdi # imm = 0x8000000000000001
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movq	$-0x7fffffff, %rdi      # imm = 0x80000001
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movq	$-0x80000000, %rdi      # imm = 0x80000000
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	retq
