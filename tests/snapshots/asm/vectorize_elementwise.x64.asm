
vectorize_elementwise.x64:	file format elf64-x86-64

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

<larger_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vmovups	0x20(%r8), %ymm3
               	vmaxpd	%ymm2, %ymm0, %ymm0
               	vmaxpd	%ymm3, %ymm1, %ymm1
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vcomisd	%xmm1, %xmm0
               	ja	<addr>
               	vmovaps	%xmm1, %xmm0
               	jmp	<addr>
               	retq

<larger_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	comisd	%xmm1, %xmm0
               	ja	<addr>
               	movapd	%xmm1, %xmm0
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<smaller_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vmovups	0x20(%r8), %ymm3
               	vminpd	%ymm2, %ymm0, %ymm0
               	vminpd	%ymm3, %ymm1, %ymm1
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vcomisd	%xmm0, %xmm1
               	ja	<addr>
               	vmovaps	%xmm1, %xmm0
               	jmp	<addr>
               	retq

<smaller_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	comisd	%xmm0, %xmm1
               	ja	<addr>
               	movapd	%xmm1, %xmm0
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<other_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vmovups	0x20(%r8), %ymm3
               	vminpd	%ymm0, %ymm2, %ymm0
               	vminpd	%ymm1, %ymm3, %ymm1
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm1
               	vmovq	(%rsi,%rax,8), %xmm0
               	vcomisd	%xmm0, %xmm1
               	ja	<addr>
               	vmovaps	%xmm1, %xmm0
               	jmp	<addr>
               	retq

<other_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm1
               	vmovq	(%rsi,%rax,8), %xmm0
               	comisd	%xmm0, %xmm1
               	ja	<addr>
               	movapd	%xmm1, %xmm0
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<at_least_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vcmplepd	%ymm0, %ymm1, %ymm2
               	vblendvpd	%ymm2, %ymm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vcomisd	%xmm1, %xmm0
               	jae	<addr>
               	vmovaps	%xmm1, %xmm0
               	jmp	<addr>
               	retq

<at_least_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	comisd	%xmm1, %xmm0
               	jae	<addr>
               	movapd	%xmm1, %xmm0
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<not_above_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vmovups	0x20(%r8), %ymm3
               	vminpd	%ymm0, %ymm2, %ymm0
               	vminpd	%ymm1, %ymm3, %ymm1
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vcomisd	%xmm1, %xmm0
               	jbe	<addr>
               	vmovaps	%xmm1, %xmm0
               	jmp	<addr>
               	retq

<not_above_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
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
               	movapd	%xmm1, %xmm0
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<not_below_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vcmplepd	%ymm1, %ymm0, %ymm2
               	vblendvpd	%ymm2, %ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vcomisd	%xmm0, %xmm1
               	jb	<addr>
               	vmovaps	%xmm1, %xmm0
               	jmp	<addr>
               	retq

<not_below_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	comisd	%xmm0, %xmm1
               	jb	<addr>
               	movapd	%xmm1, %xmm0
               	nop
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<equal_f64>:
               	movslq	%edi, %rdi
               	vmovaps	%xmm0, %xmm1
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	vbroadcastsd	%xmm1, %ymm2
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm3
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vcmpeqpd	%ymm0, %ymm3, %ymm3
               	vblendvpd	%ymm3, %ymm2, %ymm0, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm2
               	vmovq	(%rsi,%rax,8), %xmm0
               	vucomisd	%xmm0, %xmm2
               	jp	<addr>
               	jne	<addr>
               	vmovaps	%xmm1, %xmm0
               	jmp	<addr>
               	retq

<equal_f64_ref>:
               	subq	$0x18, %rsp
               	movapd	%xmm0, %xmm1
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm2
               	vmovq	(%rsi,%rax,8), %xmm0
               	nopl	(%rax,%rax)
               	ucomisd	%xmm0, %xmm2
               	jp	<addr>
               	jne	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<larger_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm2
               	vmovups	0x20(%r8), %ymm3
               	vmaxps	%ymm2, %ymm0, %ymm0
               	vmaxps	%ymm3, %ymm1, %ymm1
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rdx,%rax,4), %xmm0
               	vmovss	(%rsi,%rax,4), %xmm1
               	vcomiss	%xmm1, %xmm0
               	ja	<addr>
               	vmovaps	%xmm1, %xmm0
               	jmp	<addr>
               	retq

<larger_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movss	%xmm0, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm0
               	movss	(%rsi,%rax,4), %xmm1
               	comiss	%xmm1, %xmm0
               	ja	<addr>
               	movapd	%xmm1, %xmm0
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<clamped_f32>:
               	movapd	%xmm0, %xmm2
               	xorl	%eax, %eax
               	jmp	<addr>
               	movss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movss	(%rdx,%rax,4), %xmm0
               	xorps	%xmm1, %xmm1
               	nopl	(%rax)
               	comiss	%xmm0, %xmm1
               	jbe	<addr>
               	xorps	%xmm0, %xmm0
               	jmp	<addr>
               	comiss	%xmm2, %xmm0
               	jbe	<addr>
               	movapd	%xmm2, %xmm0
               	jmp	<addr>
               	retq

<clamped_f32_ref>:
               	subq	$0x18, %rsp
               	movapd	%xmm0, %xmm2
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movss	%xmm0, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm0
               	xorps	%xmm1, %xmm1
               	comiss	%xmm0, %xmm1
               	jbe	<addr>
               	xorps	%xmm0, %xmm0
               	nop
               	jmp	<addr>
               	comiss	%xmm2, %xmm0
               	jbe	<addr>
               	movapd	%xmm2, %xmm0
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<larger_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpmaxsd	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rdx,%rax,4), %rcx
               	movslq	(%rsi,%rax,4), %r8
               	cmpl	%r8d, %ecx
               	cmovleq	%r8, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<larger_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rdx,%rax,4), %rcx
               	movslq	(%rsi,%rax,4), %r8
               	cmpl	%r8d, %ecx
               	cmovleq	%r8, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<larger_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rdx,%rcx), %r10
               	vmovups	(%r10), %ymm1
               	vpmaxud	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rsi,%rax,4), %ecx
               	movl	(%rdx,%rax,4), %r8d
               	cmpl	%r8d, %ecx
               	cmovbeq	%r8, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<larger_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rsi,%rax,4), %ecx
               	movl	(%rdx,%rax,4), %r8d
               	cmpl	%r8d, %ecx
               	cmovbeq	%r8, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<smaller_i16>:
               	movslq	%edi, %rdi
               	movswq	%cx, %rcx
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r9
               	shlq	%r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpminsw	%ymm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	(%rdx,%rax,2), %rcx
               	movswq	(%rsi,%rax,2), %r8
               	cmpl	%r8d, %ecx
               	cmovgeq	%r8, %rcx
               	movw	%cx, (%rsi,%rax,2)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<smaller_i16_ref>:
               	subq	$0x18, %rsp
               	movswq	%cx, %rcx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movswq	(%rdx,%rax,2), %rcx
               	movswq	(%rsi,%rax,2), %r8
               	cmpl	%r8d, %ecx
               	cmovgeq	%r8, %rcx
               	movw	%cx, (%rsi,%rax,2)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<smaller_u8>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vpminub	<rip>, %ymm0, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movzbq	(%rdx,%rax), %rcx
               	movl	$0xc8, %r8d
               	cmpl	$0xc8, %ecx
               	cmovgq	%r8, %rcx
               	movb	%cl, (%rsi,%rax)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<smaller_u8_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movzbq	(%rdx,%rax), %rcx
               	movl	$0xc8, %r8d
               	cmpl	$0xc8, %ecx
               	cmovgq	%r8, %rcx
               	movb	%cl, (%rsi,%rax)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<larger_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vpcmpgtq	%ymm1, %ymm0, %ymm2
               	vpblendvb	%ymm2, %ymm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rdx,%rax,8), %rcx
               	movq	(%rsi,%rax,8), %r8
               	cmpq	%r8, %rcx
               	cmovleq	%r8, %rcx
               	movq	%rcx, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<larger_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rdx,%rax,8), %rcx
               	movq	(%rsi,%rax,8), %r8
               	cmpq	%r8, %rcx
               	cmovleq	%r8, %rcx
               	movq	%rcx, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<f32_of_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vcvtdq2ps	%ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	nopl	(%rax)
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rdx,%rax,4), %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2ss	%rcx, %xmm0, %xmm0
               	vmovss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<f32_of_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rdx,%rax,4), %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rcx, %xmm0
               	movss	%xmm0, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<f32_of_u32>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rdx,%rax,4), %ecx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rcx, %xmm0
               	movss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<f32_of_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rdx,%rax,4), %ecx
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rcx, %xmm0
               	movss	%xmm0, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<f64_of_i64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rdx,%rax,8), %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<f64_of_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movq	(%rdx,%rax,8), %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<f64_of_u64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rdx,%rax,8), %rcx
               	xorps	%xmm0, %xmm0
               	movq	%rcx, %r10
               	testq	%r10, %r10
               	js	<addr>
               	cvtsi2sd	%r10, %xmm0
               	jmp	<addr>
               	movq	%r10, %r11
               	shrq	%r11
               	andq	$0x1, %r10
               	orq	%r10, %r11
               	cvtsi2sd	%r11, %xmm0
               	addsd	%xmm0, %xmm0
               	movsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<f64_of_u64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	movq	(%rdx,%rax,8), %rcx
               	xorps	%xmm0, %xmm0
               	movq	%rcx, %r10
               	testq	%r10, %r10
               	js	<addr>
               	cvtsi2sd	%r10, %xmm0
               	jmp	<addr>
               	movq	%r10, %r11
               	shrq	%r11
               	andq	$0x1, %r10
               	orq	%r10, %r11
               	cvtsi2sd	%r11, %xmm0
               	addsd	%xmm0, %xmm0
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<i64_of_f64>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vdivsd	<rip>, %xmm0, %xmm0 # <addr>
               	cvttsd2si	%xmm0, %rcx
               	movq	%rcx, %cs:(%rsi,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<i64_of_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vdivsd	<rip>, %xmm0, %xmm0 # <addr>
               	cvttsd2si	%xmm0, %rcx
               	movq	%rcx, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<scaled_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vbroadcastss	%xmm0, %ymm1
               	vmovss	<rip>, %xmm2 # <addr>
               	vbroadcastss	%xmm2, %ymm2
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm3
               	vcvtdq2ps	%ymm3, %ymm3
               	vmovaps	%ymm1, %ymm4
               	vfmadd231ps	%ymm2, %ymm3, %ymm4 # ymm4 = (ymm3 * ymm2) + ymm4
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm4, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	%cs:(%rdx,%rax,4), %rcx
               	vxorps	%xmm1, %xmm1, %xmm1
               	vcvtsi2ss	%rcx, %xmm1, %xmm1
               	vfmadd132ss	<rip>, %xmm0, %xmm1 # xmm1 = (xmm1 * mem) + xmm0
                                                # <addr>
               	vmovss	%xmm1, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<scaled_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movslq	(%rdx,%rax,4), %rcx
               	xorps	%xmm1, %xmm1
               	cvtsi2ss	%rcx, %xmm1
               	vfmadd132ss	<rip>, %xmm0, %xmm1 # xmm1 = (xmm1 * mem) + xmm0
                                                # <addr>
               	movss	%xmm1, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<i32_of_f32>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movss	(%rdx,%rax,4), %xmm0
               	cvttss2si	%xmm0, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<i32_of_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm0
               	cvttss2si	%xmm0, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<u32_of_f32>:
               	xorl	%eax, %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movss	(%rdx,%rax,4), %xmm0
               	cvttss2si	%xmm0, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<u32_of_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm0
               	cvttss2si	%xmm0, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<root_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vsqrtpd	%ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	nopl	(%rax)
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vsqrtsd	%xmm0, %xmm0, %xmm0
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<root_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	sqrtsd	%xmm0, %xmm0
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<root_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vsqrtps	%ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	nopl	(%rax)
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rdx,%rax,4), %xmm0
               	vsqrtss	%xmm0, %xmm0, %xmm0
               	vmovss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<root_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm0
               	sqrtss	%xmm0, %xmm0
               	movss	%xmm0, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<size_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vpand	<rip>, %ymm0, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vandpd	<rip>, %xmm0, %xmm0 # <addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<size_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vandpd	<rip>, %xmm0, %xmm0 # <addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<size_f32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vpand	<rip>, %ymm0, %ymm0 # <addr>
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovss	(%rdx,%rax,4), %xmm0
               	vandpd	<rip>, %xmm0, %xmm0 # <addr>
               	vmovss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<size_f32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movss	(%rdx,%rax,4), %xmm0
               	vandpd	<rip>, %xmm0, %xmm0 # <addr>
               	movss	%xmm0, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<length_f64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	(%r8), %ymm1
               	vmulpd	%ymm1, %ymm1, %ymm1
               	vfmadd231pd	%ymm0, %ymm0, %ymm1 # ymm1 = (ymm0 * ymm0) + ymm1
               	vsqrtpd	%ymm1, %ymm0
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vmulsd	%xmm1, %xmm1, %xmm1
               	vfmadd213sd	%xmm1, %xmm0, %xmm0 # xmm0 = (xmm0 * xmm0) + xmm1
               	vsqrtsd	%xmm0, %xmm0, %xmm0
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<length_f64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	mulsd	%xmm1, %xmm1
               	vfmadd213sd	%xmm1, %xmm0, %xmm0 # xmm0 = (xmm0 * xmm0) + xmm1
               	sqrtsd	%xmm0, %xmm0
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<negated_f64>:
               	movslq	%edi, %rdi
               	xorl	%r8d, %r8d
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	leaq	(%rdx,%rcx), %r10
               	vmovups	(%r10), %ymm0
               	vpxor	<rip>, %ymm0, %ymm2 # <addr>
               	vcmpltpd	%ymm1, %ymm0, %ymm3
               	vblendvpd	%ymm3, %ymm2, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r10
               	vmovups	%ymm0, (%r10)
               	addq	$0x20, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	jmp	<addr>
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	vmovq	(%rdx,%rax,8), %xmm0
               	vmovq	%r8, %xmm14
               	vcomisd	%xmm0, %xmm14
               	jbe	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	retq
               	movq	%r8, %rax
               	jmp	<addr>

<negated_f64_ref>:
               	subq	$0x18, %rsp
               	xorl	%ecx, %ecx
               	movl	%ecx, 0x8(%rsp)
               	jmp	<addr>
               	movsd	%xmm0, (%rsi,%rax,8)
               	movl	%cs:0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	0x8(%rsp), %rax
               	vmovq	(%rdx,%rax,8), %xmm0
               	movq	%rcx, %xmm14
               	comisd	%xmm0, %xmm14
               	jbe	<addr>
               	vxorpd	<rip>, %xmm0, %xmm0 # <addr>
               	jmp	<addr>
               	addq	$0x18, %rsp
               	retq

<size_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vpabsd	%ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	nopl	(%rax)
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rdx,%rax,4), %rcx
               	testl	%ecx, %ecx
               	setl	%r8b
               	movzbq	%r8b, %r8
               	movq	%rcx, %r9
               	negq	%r9
               	testq	%r8, %r8
               	cmovneq	%r9, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<size_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	%cs:0x8(%rsp), %rcx
               	movslq	(%rdx,%rcx,4), %rax
               	testl	%eax, %eax
               	setl	%r8b
               	movzbq	%r8b, %r8
               	movq	%rax, %r9
               	negq	%r9
               	testq	%r8, %r8
               	cmovneq	%r9, %rax
               	movl	%eax, (%rsi,%rcx,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<size_i16>:
               	movslq	%edi, %rdi
               	movswq	%cx, %rcx
               	xorl	%eax, %eax
               	cmpl	$0x20, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r8
               	shlq	%r8
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vpabsw	%ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movswq	%cs:(%rdx,%rax,2), %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovlq	%r8, %rcx
               	movw	%cx, (%rsi,%rax,2)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<size_i16_ref>:
               	subq	$0x18, %rsp
               	movswq	%cx, %rcx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rcx
               	movswq	(%rdx,%rcx,2), %rax
               	movq	%rax, %r8
               	negq	%r8
               	testl	%eax, %eax
               	cmovlq	%r8, %rax
               	movw	%ax, (%rsi,%rcx,2)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<size_i8>:
               	movslq	%edi, %rdi
               	movsbq	%cl, %rcx
               	xorl	%eax, %eax
               	cmpl	$0x40, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x20, %rax
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vpabsb	%ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r8
               	vmovups	%ymm0, (%r8)
               	addq	$0x20, %rcx
               	cmpq	%rax, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movsbq	(%rdx,%rax), %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovlq	%r8, %rcx
               	movb	%cl, (%rsi,%rax)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<size_i8_ref>:
               	subq	$0x18, %rsp
               	movsbq	%cl, %rcx
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rcx
               	movsbq	(%rdx,%rcx), %rax
               	movq	%rax, %r8
               	negq	%r8
               	testl	%eax, %eax
               	cmovlq	%r8, %rax
               	movb	%al, (%rsi,%rcx)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<size_i64>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x8, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vpsubq	%ymm0, %ymm1, %ymm2
               	vpcmpgtq	%ymm0, %ymm1, %ymm3
               	vpblendvb	%ymm3, %ymm2, %ymm0, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movq	(%rdx,%rax,8), %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testq	%rcx, %rcx
               	cmovlq	%r8, %rcx
               	movq	%rcx, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<size_i64_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movq	%rax, %r8
               	negq	%r8
               	testq	%rax, %rax
               	cmovlq	%r8, %rax
               	movq	%rax, (%rsi,%rcx,8)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<minus_size_i32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm1, %xmm1, %xmm1
               	leaq	(%rdx,%rcx), %r9
               	vmovups	(%r9), %ymm0
               	vpsubd	%ymm0, %ymm1, %ymm2
               	vpcmpgtd	%ymm0, %ymm1, %ymm3
               	vpblendvb	%ymm3, %ymm0, %ymm2, %ymm0
               	leaq	(%rsi,%rcx), %r9
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movslq	(%rdx,%rax,4), %rcx
               	movq	%rcx, %r8
               	negq	%r8
               	testl	%ecx, %ecx
               	cmovgeq	%r8, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<minus_size_i32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rcx
               	movslq	(%rdx,%rcx,4), %rax
               	movq	%rax, %r8
               	negq	%r8
               	testl	%eax, %eax
               	cmovgeq	%r8, %rax
               	movl	%eax, (%rsi,%rcx,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<same_u32>:
               	movslq	%edi, %rdi
               	xorl	%eax, %eax
               	cmpl	$0x10, %edi
               	jl	<addr>
               	movq	%rdi, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %r9
               	shlq	$0x2, %r9
               	xorl	%ecx, %ecx
               	leaq	(%rdx,%rcx), %r8
               	vmovups	(%r8), %ymm0
               	vmovups	0x20(%r8), %ymm1
               	leaq	(%rsi,%rcx), %r8
               	vmovups	%ymm0, (%r8)
               	vmovups	%ymm1, 0x20(%r8)
               	addq	$0x40, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	%edi, %eax
               	jge	<addr>
               	movl	(%rdx,%rax,4), %ecx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	%edi, %eax
               	jl	<addr>
               	retq

<same_u32_ref>:
               	subq	$0x18, %rsp
               	movl	$0x0, 0x8(%rsp)
               	jmp	<addr>
               	movslq	0x8(%rsp), %rax
               	movl	(%rdx,%rax,4), %ecx
               	movl	%ecx, (%rsi,%rax,4)
               	movl	0x8(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	cmpl	%edi, %eax
               	jl	<addr>
               	addq	$0x18, %rsp
               	retq

<main>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movl	%esi, (%rdx,%rax,4)
               	movl	%esi, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movl	%edi, (%rdx,%rax,4)
               	movl	%edi, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movl	%esi, (%rdx,%rax,4)
               	movl	%esi, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movl	%edi, (%rdx,%rax,4)
               	movl	%edi, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movw	%si, (%rdx,%rax,2)
               	movw	%si, (%rcx,%rax,2)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movw	%di, (%rdx,%rax,2)
               	movw	%di, (%rcx,%rax,2)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movw	%cx, (%rdi,%rax,2)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x52, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	%rax, %rcx
               	negq	%rcx
               	testb	$0x1, %al
               	cmovneq	%rax, %rcx
               	andl	$0xff, %ecx
               	movb	%cl, (%rsi,%rax)
               	movb	%cl, (%rdx,%rax)
               	leaq	<rip>, %rdi # <addr>
               	imulq	$0x15555556, %rax, %rcx # imm = 0x15555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	movq	%rax, %r8
               	subq	%rcx, %r8
               	movq	(%rdi,%r8,8), %rcx
               	andl	$0xff, %ecx
               	movb	%cl, (%rsi,%rax)
               	movb	%cl, (%rdx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rdi,%rcx,8), %rcx
               	movb	%cl, (%rsi,%rax)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x29, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movq	%rsi, (%rdx,%rax,8)
               	movq	%rsi, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movq	%rdi, (%rdx,%rax,8)
               	movq	%rdi, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movq	%rcx, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rdi,%rcx,8), %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rdi,%rcx,8), %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rdi,%rcx,8), %rcx
               	movq	%rcx, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	nopw	(%rax,%rax)
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rdi,%rcx,8), %rcx
               	movq	%rcx, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	%rax, %rcx
               	negq	%rcx
               	testb	$0x1, %al
               	cmovneq	%rax, %rcx
               	movq	%rcx, (%rsi,%rax,8)
               	movq	%rcx, (%rdx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rdi,%rcx,8), %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	movsd	%xmm0, (%rsi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rdi,%rcx,8), %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	%rax, %rcx
               	negq	%rcx
               	testb	$0x1, %al
               	cmovneq	%rax, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	movl	%ecx, (%rdx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rdi,%rcx,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	%rax, %rcx
               	negq	%rcx
               	testb	$0x1, %al
               	cmovneq	%rax, %rcx
               	movl	%ecx, (%rsi,%rax,4)
               	movl	%ecx, (%rdx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rdi,%rcx,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rsi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax)
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2ss	%rsi, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdx,%rax,4)
               	movss	%xmm0, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	cvtsd2ss	%xmm0, %xmm0
               	movss	%xmm0, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movss	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rsi, %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x13b13b14, %rax, %rdi # imm = 0x13B13B14
               	shrq	$0x20, %rdi
               	imulq	$0xd, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	vmovq	(%rsi,%r8,8), %xmm0
               	movsd	%xmm0, (%rdx,%rax,8)
               	movsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x13b13b14, %rcx, %rdx # imm = 0x13B13B14
               	shrq	$0x20, %rdx
               	imulq	$0xd, %rdx, %rdx
               	subq	%rdx, %rcx
               	vmovq	(%rsi,%rcx,8), %xmm0
               	movsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	movsd	<rip>, %xmm0 # <addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movl	%esi, (%rdx,%rax,4)
               	movl	%esi, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movl	%edi, (%rdx,%rax,4)
               	movl	%edi, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movw	%si, (%rdx,%rax,2)
               	movw	%si, (%rcx,%rax,2)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movw	%di, (%rdx,%rax,2)
               	movw	%di, (%rcx,%rax,2)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movw	%cx, (%rdi,%rax,2)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x52, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movb	%sil, (%rdx,%rax)
               	movb	%sil, (%rcx,%rax)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movb	%dil, (%rdx,%rax)
               	movb	%dil, (%rcx,%rax)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movb	%cl, (%rdi,%rax)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x29, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopl	(%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movq	%rsi, (%rdx,%rax,8)
               	movq	%rsi, (%rcx,%rax,8)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movq	%rdi, (%rdx,%rax,8)
               	movq	%rdi, (%rcx,%rax,8)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movq	%rcx, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x148, %edx            # imm = 0x148
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movl	%esi, (%rdx,%rax,4)
               	movl	%esi, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movl	%edi, (%rdx,%rax,4)
               	movl	%edi, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	movq	$-0x1, %rbp
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, %rsi
               	negq	%rsi
               	testb	$0x1, %al
               	cmovneq	%rax, %rsi
               	movl	%esi, (%rdx,%rax,4)
               	movl	%esi, (%rcx,%rax,4)
               	leaq	<rip>, %rsi # <addr>
               	imulq	$0x15555556, %rax, %rdi # imm = 0x15555556
               	shrq	$0x20, %rdi
               	imulq	$0xc, %rdi, %rdi
               	movq	%rax, %r8
               	subq	%rdi, %r8
               	movq	(%rsi,%r8,8), %rdi
               	movl	%edi, (%rdx,%rax,4)
               	movl	%edi, (%rcx,%rax,4)
               	leaq	<rip>, %rdi # <addr>
               	leaq	(%rax,%rax,4), %rcx
               	addq	%rbx, %rcx
               	imulq	$0x15555556, %rcx, %rdx # imm = 0x15555556
               	shrq	$0x20, %rdx
               	imulq	$0xc, %rdx, %rdx
               	subq	%rdx, %rcx
               	movq	(%rsi,%rcx,8), %rcx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jle	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	movq	%rbp, %rdi
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x5, %ecx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xa4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0xd, %ebx
               	jl	<addr>
               	incl	%ebp
               	cmpl	$0x28, %ebp
               	jle	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
               	movq	%rbp, %rsi
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq
