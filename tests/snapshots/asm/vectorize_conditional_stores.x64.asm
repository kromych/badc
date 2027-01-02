
vectorize_conditional_stores.x64:	file format elf64-x86-64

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

<raise_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vcmpltpd	%ymm0, %ymm1, %ymm1
               	vtestpd	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovpd	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vcomisd	%xmm1, %xmm0
               	jbe	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	jmp	<addr>
               	retq

<raise_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	comisd	%xmm1, %xmm0
               	jbe	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<raise_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vcmpltps	%ymm0, %ymm1, %ymm1
               	vtestps	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovps	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rdx,%rax,4), %xmm0
               	vmovss	(%rsi,%rax,4), %xmm1
               	vcomiss	%xmm1, %xmm0
               	jbe	<addr>
               	vmovss	%xmm0, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<raise_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm0
               	movss	(%rsi,%rax,4), %xmm1
               	comiss	%xmm1, %xmm0
               	jbe	<addr>
               	movss	%xmm0, (%rsi,%rax,4)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<raise_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vpcmpgtd	%ymm1, %ymm0, %ymm1
               	vtestps	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovps	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rdx,%rax,4), %ecx
               	cmpl	(%rsi,%rax,4), %ecx
               	jle	<addr>
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<raise_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rdx,%rax,4), %ecx
               	cmpl	(%rsi,%rax,4), %ecx
               	jle	<addr>
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<raise_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vpxor	<rip>, %ymm0, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm1 # <addr>
               	vpcmpgtd	%ymm1, %ymm2, %ymm1
               	vtestps	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovps	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rdx,%rax,4), %ecx
               	cmpl	(%rsi,%rax,4), %ecx
               	jbe	<addr>
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<raise_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rdx,%rax,4), %ecx
               	cmpl	(%rsi,%rax,4), %ecx
               	jbe	<addr>
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<raise_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vpcmpgtq	%ymm1, %ymm0, %ymm1
               	vtestpd	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovpd	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rdx,%rax,8), %rcx
               	cmpq	(%rsi,%rax,8), %rcx
               	jle	<addr>
               	movq	%rcx, (%rsi,%rax,8)
               	jmp	<addr>
               	retq

<raise_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rdx,%rax,8), %rcx
               	cmpq	(%rsi,%rax,8), %rcx
               	jle	<addr>
               	movq	%rcx, (%rsi,%rax,8)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<raise_u64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vpxor	<rip>, %ymm0, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm1 # <addr>
               	vpcmpgtq	%ymm1, %ymm2, %ymm1
               	vtestpd	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovpd	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	nopl	(%rax,%rax)
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rdx,%rax,8), %rcx
               	cmpq	(%rsi,%rax,8), %rcx
               	jbe	<addr>
               	movq	%rcx, (%rsi,%rax,8)
               	jmp	<addr>
               	retq

<raise_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rdx,%rax,8), %rcx
               	cmpq	(%rsi,%rax,8), %rcx
               	jbe	<addr>
               	movq	%rcx, (%rsi,%rax,8)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<raise_i16>:
               	movswq	%cx, %rcx
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	(%rdx,%rax,2), %rcx
               	movswq	(%rsi,%rax,2), %r8
               	cmpl	%r8d, %ecx
               	jle	<addr>
               	movw	%cx, (%rsi,%rax,2)
               	jmp	<addr>
               	retq

<raise_i16_ref>:
               	subq	$0x18, %rsp
               	movswq	%cx, %rcx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movswq	(%rdx,%rax,2), %rcx
               	movswq	(%rsi,%rax,2), %r8
               	cmpl	%r8d, %ecx
               	jle	<addr>
               	movw	%cx, (%rsi,%rax,2)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<unordered_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm1
               	vcmpnlepd	%ymm1, %ymm0, %ymm1
               	vtestpd	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovpd	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vcomisd	%xmm0, %xmm1
               	jae	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	jmp	<addr>
               	retq

<unordered_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	comisd	%xmm0, %xmm1
               	jae	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<unordered_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	vbroadcastss	%xmm0, %ymm1
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm2
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm3
               	vcmpnleps	%ymm2, %ymm3, %ymm2
               	vtestps	%ymm2, %ymm2
               	je	<addr>
               	vmaskmovps	%ymm1, %ymm2, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rdx,%rax,4), %xmm1
               	vmovss	(%rsi,%rax,4), %xmm2
               	vcomiss	%xmm2, %xmm1
               	jae	<addr>
               	vmovss	%xmm0, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<unordered_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm1
               	movss	(%rsi,%rax,4), %xmm2
               	comiss	%xmm2, %xmm1
               	jae	<addr>
               	movss	%xmm0, (%rsi,%rax,4)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<unequal_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r8
               	shlq	$0x3, %r8
               	leaq	(%rsi,%r8), %r9
               	leaq	(%rdx,%r8), %r10
               	cmpq	%rdx, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	vbroadcastsd	%xmm0, %ymm2
               	leaq	(%rdx,%rax), %r9
               	vmovups	(%r9), %ymm1
               	vcmpneqpd	%ymm2, %ymm1, %ymm3
               	leaq	(%rsi,%rax), %r9
               	vtestpd	%ymm3, %ymm3
               	je	<addr>
               	vmaskmovpd	%ymm1, %ymm3, (%r9)
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm1
               	vucomisd	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	vmovsd	%xmm1, (%rsi,%rax,8)
               	jmp	<addr>
               	retq

<unequal_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm1
               	ucomisd	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	movsd	%xmm1, (%rsi,%rax,8)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<clamp_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	xorl	%edx, %edx
               	vmovd	%ecx, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	leaq	(%rsi,%rdx), %r8
               	vmovups	(%r8), %ymm1
               	vpcmpgtd	%ymm0, %ymm1, %ymm1
               	vtestps	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovps	%ymm0, %ymm1, (%r8)
               	addq	$0x20, %rdx
               	cmpq	%r9, %rdx
               	jne	<addr>
               	jmp	<addr>
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	%ecx, (%rsi,%rax,4)
               	jle	<addr>
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<clamp_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	%ecx, (%rsi,%rax,4)
               	jle	<addr>
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<both_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %r10
               	shlq	$0x3, %r10
               	leaq	(%rsi,%r10), %r8
               	leaq	(%rdx,%r10), %r9
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	orq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	vbroadcastsd	%xmm0, %ymm3
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm1
               	leaq	(%rsi,%rax), %r9
               	vmovups	(%r9), %ymm2
               	vcmpltpd	%ymm2, %ymm1, %ymm4
               	vtestpd	%ymm4, %ymm4
               	je	<addr>
               	vmaskmovpd	%ymm1, %ymm4, (%r9)
               	vcmpltpd	%ymm2, %ymm1, %ymm1
               	vtestpd	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovpd	%ymm3, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm1
               	vmovq	(%rsi,%rax,8), %xmm2
               	nop
               	vcomisd	%xmm1, %xmm2
               	jbe	<addr>
               	vmovsd	%xmm1, (%rsi,%rax,8)
               	vmovsd	%xmm0, (%rdx,%rax,8)
               	jmp	<addr>
               	retq

<both_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm1
               	vmovq	(%rsi,%rax,8), %xmm2
               	comisd	%xmm1, %xmm2
               	jbe	<addr>
               	movsd	%xmm1, (%rsi,%rax,8)
               	movsd	%xmm0, (%rdx,%rax,8)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<either_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r10
               	shlq	$0x2, %r10
               	leaq	(%rsi,%r10), %r8
               	leaq	(%rdx,%r10), %r9
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	orq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	vbroadcastss	%xmm0, %ymm3
               	leaq	(%rdx,%rax), %r8
               	vmovups	(%r8), %ymm1
               	leaq	(%rsi,%rax), %r9
               	vmovups	(%r9), %ymm2
               	vcmpltps	%ymm2, %ymm1, %ymm4
               	vtestps	%ymm4, %ymm4
               	je	<addr>
               	vmaskmovps	%ymm1, %ymm4, (%r9)
               	vcmpnltps	%ymm2, %ymm1, %ymm1
               	vtestps	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovps	%ymm3, %ymm1, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rdx,%rax,4), %xmm1
               	vmovss	(%rsi,%rax,4), %xmm2
               	nop
               	vcomiss	%xmm1, %xmm2
               	jbe	<addr>
               	vmovss	%xmm1, (%rsi,%rax,4)
               	jmp	<addr>
               	vmovss	%xmm0, (%rdx,%rax,4)
               	jmp	<addr>
               	retq

<either_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm1
               	movss	(%rsi,%rax,4), %xmm2
               	comiss	%xmm1, %xmm2
               	jbe	<addr>
               	movss	%xmm1, (%rsi,%rax,4)
               	jmp	<addr>
               	movss	%xmm0, (%rdx,%rax,4)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<arms_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r9
               	shlq	$0x2, %r9
               	leaq	(%rsi,%r9), %r8
               	leaq	(%rdx,%r9), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rdx,%rax), %r10
               	vmovups	(%r10), %ymm1
               	vpsubd	<rip>, %ymm0, %ymm3 # <addr>
               	vpcmpgtd	%ymm0, %ymm1, %ymm0
               	vpxor	%ymm2, %ymm0, %ymm0
               	vpblendvb	%ymm0, %ymm3, %ymm1, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rax
               	cmpq	%r9, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	movl	(%rdx,%rax,4), %r8d
               	cmpl	%ecx, %r8d
               	jle	<addr>
               	movl	%r8d, (%rsi,%rax,4)
               	jmp	<addr>
               	decl	%ecx
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<arms_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rsi,%rax,4), %ecx
               	movl	(%rdx,%rax,4), %r8d
               	cmpl	%ecx, %r8d
               	jle	<addr>
               	movl	%r8d, (%rsi,%rax,4)
               	jmp	<addr>
               	decl	%ecx
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<arms_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x20, %rcx
               	leaq	(%rsi,%rcx), %r8
               	leaq	(%rdx,%rcx), %r9
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	orq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%eax, %eax
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	vpbroadcastd	<rip>, %ymm1 # <addr>
               	vpcmpeqd	%ymm2, %ymm2, %ymm2
               	leaq	(%rsi,%rax), %r8
               	vmovups	(%r8), %ymm3
               	leaq	(%rdx,%rax), %r9
               	vmovups	(%r9), %ymm4
               	vpxor	<rip>, %ymm4, %ymm4 # <addr>
               	vpxor	<rip>, %ymm3, %ymm3 # <addr>
               	vpcmpgtb	%ymm3, %ymm4, %ymm3
               	vpxor	%ymm2, %ymm3, %ymm3
               	vpblendvb	%ymm3, %ymm0, %ymm1, %ymm3
               	vmovups	%ymm3, (%r8)
               	addq	$0x20, %rax
               	cmpq	%rcx, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rsi,%rax), %rcx
               	movzbq	(%rdx,%rax), %r8
               	cmpl	%ecx, %r8d
               	jle	<addr>
               	movb	$0x1, (%rsi,%rax)
               	jmp	<addr>
               	movb	$0x2, (%rsi,%rax)
               	jmp	<addr>
               	retq

<arms_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rsi,%rax), %rcx
               	movzbq	(%rdx,%rax), %r8
               	cmpl	%ecx, %r8d
               	jle	<addr>
               	movb	$0x1, (%rsi,%rax)
               	jmp	<addr>
               	movb	$0x2, (%rsi,%rax)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<reset_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %r8
               	shlq	$0x2, %r8
               	leaq	(%rsi,%r8), %r9
               	leaq	(%rdx,%r8), %r10
               	cmpq	%rdx, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	vpxor	%xmm2, %xmm2, %xmm2
               	vbroadcastss	%xmm0, %ymm3
               	leaq	(%rdx,%rax), %r9
               	vmovups	(%r9), %ymm1
               	vcmpltps	%ymm1, %ymm3, %ymm4
               	leaq	(%rsi,%rax), %r9
               	vblendvps	%ymm4, %ymm1, %ymm2, %ymm1
               	vmovups	%ymm1, (%r9)
               	addq	$0x20, %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rdx,%rax,4), %xmm1
               	movl	$0x0, (%rsi,%rax,4)
               	vcomiss	%xmm0, %xmm1
               	jbe	<addr>
               	vmovss	%xmm1, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<reset_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm1
               	movl	$0x0, (%rsi,%rax,4)
               	comiss	%xmm0, %xmm1
               	jbe	<addr>
               	movss	%xmm1, (%rsi,%rax,4)
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<reset_i16>:
               	movslq	%edi, %rdi
               	movswq	%cx, %rcx
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %r8
               	andq	$-0x10, %r8
               	movq	%r8, %r11
               	shlq	%r11
               	leaq	(%rsi,%r11), %r9
               	leaq	(%rdx,%r11), %r10
               	cmpq	%rdx, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rsi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	vmovd	%ecx, %xmm1
               	vpbroadcastw	%xmm1, %ymm1
               	leaq	(%rdx,%rax), %r9
               	vmovups	(%r9), %ymm0
               	vpcmpgtw	<rip>, %ymm0, %ymm2 # <addr>
               	leaq	(%rsi,%rax), %r10
               	vpblendvb	%ymm2, %ymm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%r10)
               	vmovups	(%r10), %ymm0
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rax
               	cmpq	%r11, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%r8, %rax
               	jmp	<addr>
               	movswq	(%rsi,%rax,2), %r8
               	movw	%r8w, (%rdx,%rax,2)
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	(%rdx,%rax,2), %r8
               	movw	%cx, (%rsi,%rax,2)
               	cmpl	$0x9, %r8d
               	jle	<addr>
               	movw	%r8w, (%rsi,%rax,2)
               	jmp	<addr>
               	retq

<reset_i16_ref>:
               	subq	$0x18, %rsp
               	movswq	%cx, %rcx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movswq	(%rsi,%rax,2), %r8
               	movw	%r8w, (%rdx,%rax,2)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	movswq	(%rdx,%rax,2), %r8
               	movw	%cx, (%rsi,%rax,2)
               	cmpl	$0x9, %r8d
               	jle	<addr>
               	movw	%r8w, (%rsi,%rax,2)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<guarded_i32>:
               	xorl	%eax, %eax
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	cmpl	$0x0, (%rsi,%rax,4)
               	jle	<addr>
               	movl	(%rdx,%rax,4), %ecx
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	retq

<guarded_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	cmpl	$0x0, (%rsi,%rax,4)
               	jle	<addr>
               	movl	(%rdx,%rax,4), %ecx
               	movl	%ecx, (%rsi,%rax,4)
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<best_u32>:
               	subq	$0xa8, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	leaq	0x10(%rsp), %rdx
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rdx)
               	vmovups	%ymm14, 0x20(%rdx)
               	vmovups	%ymm14, 0x40(%rdx)
               	vmovups	%ymm14, 0x60(%rdx)
               	vmovups	%ymm14, 0x80(%rdx)
               	xorl	%r11d, %r11d
               	leaq	0xa0(%rdx), %rbx
               	movq	%r11, %rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x28, %r9d
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	leaq	(%rsi,%r8), %r10
               	leaq	0xa0(%r10), %rbp
               	cmpq	%r10, %rbx
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdx, %rbp
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	orq	%rbp, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%ecx, %ecx
               	leaq	(%r10,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpxor	<rip>, %ymm0, %ymm2 # <addr>
               	vpxor	<rip>, %ymm1, %ymm3 # <addr>
               	vpcmpgtd	%ymm3, %ymm2, %ymm2
               	vpblendvb	%ymm2, %ymm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	$0xa0, %rcx
               	jne	<addr>
               	vzeroupper
               	movq	%r9, %rcx
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x28, %ecx
               	jge	<addr>
               	leal	%cs:(%rax,%rcx), %r8d
               	movslq	%r8d, %r8
               	movl	(%rsi,%r8,4), %r8d
               	cmpl	0x10(%rsp,%rcx,4), %r8d
               	jbe	<addr>
               	movl	%r8d, 0x10(%rsp,%rcx,4)
               	jmp	<addr>
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	xorl	%ecx, %ecx
               	leal	(%r11,%r11,2), %edx
               	addl	0x10(%rsp,%rcx,4), %edx
               	leal	(%rdx,%rdx,2), %edx
               	addl	0x14(%rsp,%rcx,4), %edx
               	leal	(%rdx,%rdx,2), %edx
               	addl	0x18(%rsp,%rcx,4), %edx
               	leal	(%rdx,%rdx,2), %edx
               	movl	%edx, %r11d
               	addl	0x1c(%rsp,%rcx,4), %r11d
               	addq	$0x4, %rcx
               	cmpl	$0x28, %ecx
               	jl	<addr>
               	movq	%r11, %rax
               	popq	%rbx
               	popq	%rbp
               	addq	$0xa8, %rsp
               	retq

<best_u32_ref>:
               	subq	$0xb8, %rsp
               	leaq	(%rsp), %rcx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rcx)
               	movups	%xmm14, 0x10(%rcx)
               	movups	%xmm14, 0x20(%rcx)
               	movups	%xmm14, 0x30(%rcx)
               	movups	%xmm14, 0x40(%rcx)
               	movups	%xmm14, 0x50(%rcx)
               	movups	%xmm14, 0x60(%rcx)
               	movups	%xmm14, 0x70(%rcx)
               	movups	%xmm14, 0x80(%rcx)
               	movups	%xmm14, 0x90(%rcx)
               	xorl	%r9d, %r9d
               	movq	%r9, %rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	$0x0, %cs:0xa0(%rsp)
               	jmp	<addr>
               	movl	0xa0(%rsp), %edx
               	incl	%edx
               	movl	%edx, 0xa0(%rsp)
               	movl	0xa0(%rsp), %edx
               	cmpl	$0x28, %edx
               	jge	<addr>
               	movl	0xa0(%rsp), %edx
               	addl	%eax, %edx
               	movslq	%edx, %rdx
               	movl	(%rsi,%rdx,4), %edx
               	movslq	0xa0(%rsp), %r8
               	cmpl	(%rsp,%r8,4), %edx
               	jbe	<addr>
               	movslq	0xa0(%rsp), %rdx
               	movl	0xa0(%rsp), %r8d
               	addl	%eax, %r8d
               	movslq	%r8d, %r8
               	movl	(%rsi,%r8,4), %r8d
               	movl	%r8d, (%rsp,%rdx,4)
               	jmp	<addr>
               	incl	%eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	movl	$0x0, 0xa8(%rsp)
               	jmp	<addr>
               	leal	%cs:(%r9,%r9,2), %eax
               	movslq	0xa8(%rsp), %rdx
               	movl	%eax, %r9d
               	addl	(%rsp,%rdx,4), %r9d
               	movl	0xa8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0xa8(%rsp)
               	movl	0xa8(%rsp), %eax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	movq	%r9, %rax
               	addq	$0xb8, %rsp
               	retq

<best_u8>:
               	subq	$0x38, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	leaq	0x18(%rsp), %rdx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdx)
               	movups	%xmm14, 0x10(%rdx)
               	movq	$0x0, 0x20(%rdx)
               	xorl	%eax, %eax
               	leaq	0x20(%rdx), %rbx
               	movq	%rax, %r9
               	cmpl	%edi, %r9d
               	jge	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x20, %r10d
               	leaq	(%rsi,%r9), %r11
               	leaq	0x20(%r11), %rbp
               	cmpq	%r11, %rbx
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdx, %rbp
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	orq	%rbp, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%ecx, %ecx
               	leaq	(%r11,%rcx), %r8
               	movups	(%r8), %xmm0
               	leaq	(%rdx,%rcx), %r8
               	movups	(%r8), %xmm1
               	vpxor	<rip>, %xmm0, %xmm2 # <addr>
               	vpxor	<rip>, %xmm1, %xmm3 # <addr>
               	vpcmpgtb	%xmm3, %xmm2, %xmm2
               	vpblendvb	%xmm2, %xmm0, %xmm1, %xmm0
               	movups	%xmm0, (%r8)
               	addq	$0x10, %rcx
               	cmpq	$0x20, %rcx
               	jne	<addr>
               	movq	%r10, %rcx
               	jmp	<addr>
               	incq	%rcx
               	cmpl	$0x28, %ecx
               	jge	<addr>
               	leal	%cs:(%r9,%rcx), %r8d
               	movslq	%r8d, %r8
               	movzbq	(%rsi,%r8), %r8
               	movzbq	0x18(%rsp,%rcx), %r10
               	cmpl	%r10d, %r8d
               	jle	<addr>
               	movb	%r8b, 0x18(%rsp,%rcx)
               	jmp	<addr>
               	incq	%r9
               	cmpl	%edi, %r9d
               	jl	<addr>
               	xorl	%ecx, %ecx
               	andl	$0xff, %eax
               	leal	(%rax,%rax,2), %edx
               	movzbq	0x18(%rsp,%rcx), %rsi
               	addl	%esi, %edx
               	andl	$0xff, %edx
               	leal	(%rdx,%rdx,2), %edx
               	movzbq	0x19(%rsp,%rcx), %rsi
               	addl	%esi, %edx
               	andl	$0xff, %edx
               	leal	(%rdx,%rdx,2), %edx
               	movzbq	0x1a(%rsp,%rcx), %rsi
               	addl	%esi, %edx
               	andl	$0xff, %edx
               	leal	(%rdx,%rdx,2), %edx
               	movzbq	0x1b(%rsp,%rcx), %rax
               	addl	%edx, %eax
               	addq	$0x4, %rcx
               	cmpl	$0x28, %ecx
               	jl	<addr>
               	andl	$0xff, %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x38, %rsp
               	retq

<best_u8_ref>:
               	subq	$0x48, %rsp
               	leaq	0x8(%rsp), %rdx
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rdx)
               	movups	%xmm14, 0x10(%rdx)
               	movq	$0x0, 0x20(%rdx)
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	%edi, %ecx
               	jge	<addr>
               	movl	$0x0, 0x30(%rsp)
               	jmp	<addr>
               	movl	0x30(%rsp), %r8d
               	incl	%r8d
               	movl	%r8d, 0x30(%rsp)
               	movl	0x30(%rsp), %r8d
               	cmpl	$0x28, %r8d
               	jge	<addr>
               	movl	0x30(%rsp), %r8d
               	addl	%ecx, %r8d
               	movslq	%r8d, %r8
               	movzbq	(%rsi,%r8), %r8
               	movslq	0x30(%rsp), %r9
               	movzbq	0x8(%rsp,%r9), %r9
               	cmpl	%r9d, %r8d
               	jle	<addr>
               	movslq	0x30(%rsp), %r8
               	movl	0x30(%rsp), %r9d
               	addl	%ecx, %r9d
               	movslq	%r9d, %r9
               	movzbq	(%rsi,%r9), %r9
               	movb	%r9b, 0x8(%rsp,%r8)
               	jmp	<addr>
               	incl	%ecx
               	cmpl	%edi, %ecx
               	jl	<addr>
               	movl	$0x0, 0x38(%rsp)
               	jmp	<addr>
               	andl	$0xff, %eax
               	leal	(%rax,%rax,2), %eax
               	movslq	0x38(%rsp), %rdx
               	movzbq	0x8(%rsp,%rdx), %rcx
               	addl	%ecx, %eax
               	movl	0x38(%rsp), %ecx
               	incl	%ecx
               	movl	%ecx, 0x38(%rsp)
               	movl	0x38(%rsp), %ecx
               	cmpl	$0x28, %ecx
               	jl	<addr>
               	andl	$0xff, %eax
               	addq	$0x48, %rsp
               	retq

<show>:
               	movq	%rdi, <rip> # <addr>
               	retq

<best_shown>:
               	subq	$0xa8, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movq	%rsi, %rbx
               	leaq	0x10(%rsp), %rdi
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rdi)
               	vmovups	%ymm14, 0x20(%rdi)
               	vmovups	%ymm14, 0x40(%rdi)
               	vmovups	%ymm14, 0x60(%rdi)
               	vmovups	%ymm14, 0x80(%rdi)
               	vzeroupper
               	callq	<addr>
               	xorl	%ecx, %ecx
               	leaq	0x10(%rsp), %rax
               	leaq	0xa0(%rax), %rdi
               	cmpl	%ebp, %ecx
               	jge	<addr>
               	xorl	%eax, %eax
               	movl	$0x28, %esi
               	movq	%rcx, %rdx
               	shlq	$0x2, %rdx
               	leaq	(%rbx,%rdx), %r8
               	leaq	0x10(%rsp), %r9
               	leaq	0xa0(%r8), %r10
               	cmpq	%r8, %rdi
               	setbe	%dl
               	movzbq	%dl, %rdx
               	cmpq	%r9, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%r8,%rax), %rdx
               	vmovups	(%rdx), %ymm0
               	leaq	(%r9,%rax), %rdx
               	vmovups	(%rdx), %ymm1
               	vpcmpgtd	%ymm1, %ymm0, %ymm1
               	vtestps	%ymm1, %ymm1
               	je	<addr>
               	vmaskmovps	%ymm0, %ymm1, (%rdx)
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rsi, %rax
               	jmp	<addr>
               	incq	%rax
               	cmpl	$0x28, %eax
               	jge	<addr>
               	leal	(%rcx,%rax), %edx
               	movslq	%edx, %rdx
               	movl	(%rbx,%rdx,4), %edx
               	cmpl	0x10(%rsp,%rax,4), %edx
               	jle	<addr>
               	movl	%edx, %cs:0x10(%rsp,%rax,4)
               	jmp	<addr>
               	incq	%rcx
               	cmpl	%ebp, %ecx
               	jl	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	movl	0x10(%rsp), %eax
               	addl	0xac(%rsp), %eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0xa8, %rsp
               	retq

<main>:
               	subq	$0x2e8, %rsp            # imm = 0x2E8
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	$-0x1, %r14
               	movss	<rip>, %xmm0 # <addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r12
               	movsd	%xmm1, 0x38(%rsp)
               	movq	$-0x9, %rbx
               	leaq	(%r14,%r14,2), %rbp
               	xorl	%eax, %eax
               	jmp	<addr>
               	movsd	%xmm0, (%rdi,%rax,8)
               	movsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	%cs:(%rax,%rbp), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x2e8ba2e9, %rcx, %rdx # imm = 0x2E8BA2E9
               	sarq	$0x21, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xb, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x3, %r8d
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	imulq	$0x4ec4ec4f, %rcx, %rdx # imm = 0x4EC4EC4F
               	sarq	$0x22, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xd, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x5, %r8d
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %ecx
               	andq	$0x1, %rcx
               	subq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f800000, %r11d      # imm = 0x7F800000
               	movq	%r11, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0xff800000, %r11d      # imm = 0xFF800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	jmp	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x3, %r15
               	leaq	(%rcx,%r15), %rdx
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x780, %edx            # imm = 0x780
               	callq	<addr>
               	movslq	%eax, %rax
               	movsd	0x38(%rsp), %xmm1
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incq	%r14
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	movss	<rip>, %xmm0 # <addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movsd	%xmm1, 0x38(%rsp)
               	movq	$-0x9, %rbx
               	leaq	(%r14,%r14,2), %rbp
               	xorl	%eax, %eax
               	jmp	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	movss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rbp), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x2e8ba2e9, %rcx, %rdx # imm = 0x2E8BA2E9
               	sarq	$0x21, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xb, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x3, %r8d
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	imulq	$0x4ec4ec4f, %rcx, %rdx # imm = 0x4EC4EC4F
               	sarq	$0x22, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xd, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x5, %r8d
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %ecx
               	andq	$0x1, %rcx
               	subq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f800000, %r11d      # imm = 0x7F800000
               	movq	%r11, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0xff800000, %r11d      # imm = 0xFF800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	jmp	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movss	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movss	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	movsd	0x38(%rsp), %xmm1
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incq	%r14
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movq	%rcx, (%rdi,%rax,8)
               	movq	%rcx, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x3, %r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	%cs:(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x780, %edx            # imm = 0x780
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	nopl	(%rax,%rax)
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	movapd	%xmm0, %xmm14
               	movabsq	$0x43e0000000000000, %r11 # imm = 0x43E0000000000000
               	movq	%r11, %xmm15
               	ucomisd	%xmm15, %xmm14
               	jae	<addr>
               	cvttsd2si	%xmm14, %rcx
               	jmp	<addr>
               	subsd	%xmm15, %xmm14
               	cvttsd2si	%xmm14, %rcx
               	movabsq	$-0x8000000000000000, %r11 # imm = 0x8000000000000000
               	orq	%r11, %rcx
               	movq	%rcx, (%rdi,%rax,8)
               	movq	%rcx, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x3, %r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x780, %edx            # imm = 0x780
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	%cs:0x14(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x14(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movw	%cx, (%rdi,%rax,2)
               	movw	%cx, (%rsi,%rax,2)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	%r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1e0, %edx            # imm = 0x1E0
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	movss	<rip>, %xmm0 # <addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r12
               	movsd	%xmm1, 0x38(%rsp)
               	movq	$-0x9, %rbx
               	leaq	(%r14,%r14,2), %rbp
               	xorl	%eax, %eax
               	jmp	<addr>
               	movsd	%xmm0, (%rdi,%rax,8)
               	movsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	%cs:(%rax,%rbp), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x2e8ba2e9, %rcx, %rdx # imm = 0x2E8BA2E9
               	sarq	$0x21, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xb, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x3, %r8d
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	imulq	$0x4ec4ec4f, %rcx, %rdx # imm = 0x4EC4EC4F
               	sarq	$0x22, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xd, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x5, %r8d
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %ecx
               	andq	$0x1, %rcx
               	subq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f800000, %r11d      # imm = 0x7F800000
               	movq	%r11, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0xff800000, %r11d      # imm = 0xFF800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	jmp	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x3, %r15
               	leaq	(%rcx,%r15), %rdx
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x780, %edx            # imm = 0x780
               	callq	<addr>
               	movslq	%eax, %rax
               	movsd	0x38(%rsp), %xmm1
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incq	%r14
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	movss	<rip>, %xmm0 # <addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movsd	%xmm1, 0x38(%rsp)
               	movq	$-0x9, %rbx
               	leaq	(%r14,%r14,2), %rbp
               	xorl	%eax, %eax
               	jmp	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	movss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rbp), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x2e8ba2e9, %rcx, %rdx # imm = 0x2E8BA2E9
               	sarq	$0x21, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xb, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x3, %r8d
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	imulq	$0x4ec4ec4f, %rcx, %rdx # imm = 0x4EC4EC4F
               	sarq	$0x22, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xd, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x5, %r8d
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %ecx
               	andq	$0x1, %rcx
               	subq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f800000, %r11d      # imm = 0x7F800000
               	movq	%r11, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0xff800000, %r11d      # imm = 0xFF800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	jmp	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movss	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movss	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	movsd	0x38(%rsp), %xmm1
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incq	%r14
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	movss	<rip>, %xmm0 # <addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r12
               	movsd	%xmm1, 0x38(%rsp)
               	movq	$-0x9, %rbx
               	leaq	(%r14,%r14,2), %rbp
               	xorl	%eax, %eax
               	jmp	<addr>
               	movsd	%xmm0, (%rdi,%rax,8)
               	movsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	%cs:(%rax,%rbp), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x2e8ba2e9, %rcx, %rdx # imm = 0x2E8BA2E9
               	sarq	$0x21, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xb, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x3, %r8d
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	imulq	$0x4ec4ec4f, %rcx, %rdx # imm = 0x4EC4EC4F
               	sarq	$0x22, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xd, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x5, %r8d
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %ecx
               	andq	$0x1, %rcx
               	subq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f800000, %r11d      # imm = 0x7F800000
               	movq	%r11, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0xff800000, %r11d      # imm = 0xFF800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	jmp	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x3, %r15
               	leaq	(%rcx,%r15), %rdx
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x780, %edx            # imm = 0x780
               	callq	<addr>
               	movslq	%eax, %rax
               	movsd	0x38(%rsp), %xmm1
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incq	%r14
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	movss	<rip>, %xmm0 # <addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x50(%rax), %r12
               	movsd	%xmm1, 0x38(%rsp)
               	movq	$-0x9, %rbx
               	leaq	(%r14,%r14,2), %rbp
               	xorl	%eax, %eax
               	jmp	<addr>
               	movsd	%xmm0, (%rdi,%rax,8)
               	movsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	%cs:(%rax,%rbp), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x2e8ba2e9, %rcx, %rdx # imm = 0x2E8BA2E9
               	sarq	$0x21, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xb, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x3, %r8d
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	imulq	$0x4ec4ec4f, %rcx, %rdx # imm = 0x4EC4EC4F
               	sarq	$0x22, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xd, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x5, %r8d
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %ecx
               	andq	$0x1, %rcx
               	subq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f800000, %r11d      # imm = 0x7F800000
               	movq	%r11, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0xff800000, %r11d      # imm = 0xFF800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	jmp	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x3, %r15
               	leaq	(%rcx,%r15), %rdx
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x780, %edx            # imm = 0x780
               	callq	<addr>
               	movslq	%eax, %rax
               	movsd	0x38(%rsp), %xmm1
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incq	%r14
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	movss	<rip>, %xmm0 # <addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movsd	%xmm1, 0x38(%rsp)
               	movq	$-0x9, %rbx
               	leaq	(%r14,%r14,2), %rbp
               	xorl	%eax, %eax
               	jmp	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	movss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rbp), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x2e8ba2e9, %rcx, %rdx # imm = 0x2E8BA2E9
               	sarq	$0x21, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xb, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x3, %r8d
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	imulq	$0x4ec4ec4f, %rcx, %rdx # imm = 0x4EC4EC4F
               	sarq	$0x22, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xd, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x5, %r8d
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %ecx
               	andq	$0x1, %rcx
               	subq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f800000, %r11d      # imm = 0x7F800000
               	movq	%r11, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0xff800000, %r11d      # imm = 0xFF800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	jmp	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movss	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movss	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	movsd	0x38(%rsp), %xmm1
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incq	%r14
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0xa(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0xa(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movb	%cl, (%rdi,%rax)
               	movb	%cl, (%rsi,%rax)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %r15d
               	leaq	0xa(%rbx), %rax
               	cmpl	$0xa, %ebx
               	cmovneq	%rax, %r15
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xf0, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	movss	<rip>, %xmm0 # <addr>
               	vcvtss2sd	%xmm0, %xmm0, %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movsd	%xmm1, 0x38(%rsp)
               	movq	$-0x9, %rbx
               	leaq	(%r14,%r14,2), %rbp
               	xorl	%eax, %eax
               	jmp	<addr>
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	movss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jge	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rbp), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x2e8ba2e9, %rcx, %rdx # imm = 0x2E8BA2E9
               	sarq	$0x21, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xb, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x3, %r8d
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	imulq	$0x4ec4ec4f, %rcx, %rdx # imm = 0x4EC4EC4F
               	sarq	$0x22, %rdx
               	movq	%rdx, %r8
               	shrq	$0x3f, %r8
               	addl	%r8d, %edx
               	imull	$0xd, %edx, %edx
               	movl	%ecx, %r8d
               	subl	%edx, %r8d
               	cmpl	$0x5, %r8d
               	jne	<addr>
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	addl	%edx, %ecx
               	andq	$0x1, %rcx
               	subq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x7f800000, %r11d      # imm = 0x7F800000
               	movq	%r11, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	jmp	<addr>
               	movl	$0xff800000, %r11d      # imm = 0xFF800000
               	movq	%r11, %xmm0
               	jmp	<addr>
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	jmp	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movss	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movss	<rip>, %xmm0 # <addr>
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	callq	<addr>
               	movsd	0x38(%rsp), %xmm1
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	movsd	0x38(%rsp), %xmm1
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incq	%r14
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0x14(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x14(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movw	%cx, (%rdi,%rax,2)
               	movw	%cx, (%rsi,%rax,2)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	%r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1e0, %edx            # imm = 0x1E0
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	movq	$-0x1, %r14
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r13
               	leaq	<rip>, %rax # <addr>
               	leaq	0x28(%rax), %r12
               	movq	$-0x9, %rbx
               	leal	(%r14,%r14,2), %ebp
               	xorl	%eax, %eax
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leal	(%rax,%rbp), %ecx
               	addl	%ebx, %ecx
               	leaq	<rip>, %r8 # <addr>
               	imull	$0x7, %ecx, %ecx
               	movl	$0x88888889, %edx       # imm = 0x88888889
               	imulq	%rcx, %rdx
               	shrq	$0x23, %rdx
               	imulq	$0xf, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%r8,%rcx,8), %xmm0
               	cvttsd2si	%xmm0, %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0xf0, %eax
               	jl	<addr>
               	movl	$0xa0, %eax
               	leaq	0xa(%rbx), %rcx
               	cmpl	$0xa, %ebx
               	cmovneq	%rcx, %rax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, %r15
               	shlq	$0x2, %r15
               	leaq	(%rcx,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r13, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	(%rax,%r15), %rdx
               	movq	%r14, %rdi
               	movq	%r12, %rsi
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3c0, %edx            # imm = 0x3C0
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xa, %ebx
               	jle	<addr>
               	incl	%r14d
               	cmpl	$0x28, %r14d
               	jle	<addr>
               	xorl	%eax, %eax
               	imull	$0x9e3779b1, %eax, %edx # imm = 0x9E3779B1
               	movl	%edx, 0x90(%rsp,%rax,4)
               	imull	$0x25, %eax, %esi
               	movb	%sil, 0x40(%rsp,%rax)
               	leal	0x1(%rax), %edi
               	movl	%edi, 0x1d0(%rsp,%rax,4)
               	imull	$0x9e3779b1, %edi, %r8d # imm = 0x9E3779B1
               	movl	%r8d, 0x94(%rsp,%rax,4)
               	imull	$0x25, %edi, %edi
               	movb	%dil, 0x41(%rsp,%rax)
               	leal	0x2(%rax), %edi
               	movl	%edi, 0x1d4(%rsp,%rax,4)
               	imull	$0x9e3779b1, %edi, %r8d # imm = 0x9E3779B1
               	movl	%r8d, 0x98(%rsp,%rax,4)
               	imull	$0x25, %edi, %edi
               	movb	%dil, 0x42(%rsp,%rax)
               	leal	0x3(%rax), %edi
               	movl	%edi, 0x1d8(%rsp,%rax,4)
               	imull	$0x9e3779b1, %edi, %r8d # imm = 0x9E3779B1
               	movl	%r8d, 0x9c(%rsp,%rax,4)
               	imull	$0x25, %edi, %ecx
               	movb	%cl, 0x43(%rsp,%rax)
               	leaq	0x4(%rax), %rcx
               	movl	%ecx, 0x1dc(%rsp,%rax,4)
               	movq	%rcx, %rax
               	cmpl	$0x50, %eax
               	jl	<addr>
               	xorl	%ebx, %ebx
               	movq	%rbx, %rdi
               	leaq	0x90(%rsp), %rsi
               	callq	<addr>
               	movq	%rax, %rbp
               	movq	%rbx, %rdi
               	leaq	0x90(%rsp), %rsi
               	callq	<addr>
               	cmpl	%eax, %ebp
               	jne	<addr>
               	movq	%rbx, %rdi
               	leaq	0x40(%rsp), %rsi
               	callq	<addr>
               	movl	%eax, %ebp
               	andl	$0xff, %ebp
               	movq	%rbx, %rdi
               	leaq	0x40(%rsp), %rsi
               	callq	<addr>
               	andl	$0xff, %eax
               	cmpl	%eax, %ebp
               	jne	<addr>
               	incl	%ebx
               	cmpl	$0x28, %ebx
               	jle	<addr>
               	movl	$0x28, %edi
               	leaq	0x1d0(%rsp), %rsi
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x4, %edx
               	cmpl	$0x77, %eax
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
               	movq	%r14, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x2e8, %rsp            # imm = 0x2E8
               	retq
